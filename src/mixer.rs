//! Live sound: one-shots, rolling, wind, open-air reverb and a limiter. Ported from js/audio.js, which left this part to the browser's audio engine.
use crate::game::Cue; use cheese_core::{geo::Rng, level::Mat, sound::{self, Bank}}; use cpal::traits::{DeviceTrait, HostTrait, StreamTrait}; use std::{f32::consts::PI, sync::{Arc, mpsc}};

// ---------------------------------------------------------------- signal tools
fn stretch(x: &[f32], from: f64, to: f64) -> Vec<f32> { if from == to { return x.to_vec() } let k = from / to; (0..(x.len() as f64 / k) as usize).map(|i| { let p = i as f64 * k; let a = p as usize; let f = (p - a as f64) as f32; x.get(a).copied().unwrap_or(0.0) * (1.0 - f) + x.get(a + 1).copied().unwrap_or(0.0) * f }).collect() }
type C = [f32; 2];
fn fft(a: &mut [C], tw: &[C], inverse: bool) {
    let n = a.len(); let mut j = 0; for i in 1..n { let mut bit = n >> 1; while j & bit != 0 { j ^= bit; bit >>= 1 } j |= bit; if i < j { a.swap(i, j) } }
    let mut len = 2; while len <= n { let step = n / len; for s in (0..n).step_by(len) { for k in 0..len / 2 { let [wr, wi] = tw[k * step]; let wi = if inverse { -wi } else { wi }; let [ur, ui] = a[s + k]; let [xr, xi] = a[s + k + len / 2]; let (vr, vi) = (xr * wr - xi * wi, xr * wi + xi * wr); a[s + k] = [ur + vr, ui + vi]; a[s + k + len / 2] = [ur - vr, ui - vi] } } len *= 2 }
}
const BLOCK: usize = 256; const FFT: usize = BLOCK * 2;
/// Convolution with a long impulse response, in equal slices; adds no delay beyond the block itself.
struct Convolver { ir: Vec<Vec<C>>, past: Vec<Vec<C>>, at: usize, prev: [f32; BLOCK], tw: Arc<Vec<C>> }
impl Convolver {
    fn new(ir: &[f32], tw: &Arc<Vec<C>>) -> Self { let ir: Vec<Vec<C>> = ir.chunks(BLOCK).map(|c| { let mut a = vec![[0.0; 2]; FFT]; for (a, x) in a.iter_mut().zip(c) { a[0] = *x } fft(&mut a, tw, false); a.truncate(BLOCK + 1); a }).collect(); Convolver { past: vec![vec![[0.0; 2]; BLOCK + 1]; ir.len()], ir, at: 0, prev: [0.0; BLOCK], tw: tw.clone() } }
    fn run(&mut self, x: &[f32; BLOCK]) -> [f32; BLOCK] {
        let mut a = [[0.0f32; 2]; FFT]; for i in 0..BLOCK { a[i][0] = self.prev[i]; a[i + BLOCK][0] = x[i] } self.prev = *x; fft(&mut a, &self.tw, false); let n = self.ir.len(); self.at = (self.at + n - 1) % n; self.past[self.at].copy_from_slice(&a[..=BLOCK]);
        let mut s = [[0.0f32; 2]; FFT]; for (k, h) in self.ir.iter().enumerate() { for ((s, x), h) in s.iter_mut().zip(&self.past[(self.at + k) % n]).zip(h) { s[0] += x[0] * h[0] - x[1] * h[1]; s[1] += x[0] * h[1] + x[1] * h[0] } }
        for i in 1..BLOCK { s[FFT - i] = [s[i][0], -s[i][1]] } fft(&mut s, &self.tw, true); std::array::from_fn(|i| s[i + BLOCK][0] / FFT as f32)
    }
}
#[derive(Clone, Copy)] enum Pass { Low, High, Band }
#[derive(Clone, Copy, Default)] struct Biquad { b: [f32; 3], a: [f32; 2], z: [f32; 2] }
impl Biquad {
    /// Same formulas and units as Web Audio: Q is in dB for low and high pass.
    fn tune(&mut self, kind: Pass, hz: f32, q: f32, fs: f32) {
        let w = 2.0 * PI * hz.min(fs * 0.49) / fs; let (s, c) = w.sin_cos(); let q = if matches!(kind, Pass::Band) { q } else { 10f32.powf(q / 20.0) }; let al = s / (2.0 * q); let a0 = 1.0 + al;
        self.b = match kind { Pass::Low => [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], Pass::High => [(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0], Pass::Band => [al, 0.0, -al] }.map(|b| b / a0); self.a = [-2.0 * c / a0, (1.0 - al) / a0];
    }
    fn new(kind: Pass, hz: f32, q: f32, fs: f32) -> Self { let mut b = Biquad::default(); b.tune(kind, hz, q, fs); b }
    fn run(&mut self, x: f32) -> f32 { let y = self.b[0] * x + self.z[0]; self.z = [self.b[1] * x - self.a[0] * y + self.z[1], self.b[2] * x - self.a[1] * y]; y }
}
/// A knob that glides to its setting.
#[derive(Clone, Copy)] struct Knob { v: f32, to: f32, tc: f32 }
impl Knob { fn new(v: f32) -> Self { Knob { v, to: v, tc: 0.045 } } fn next(&mut self, dt: f32) -> f32 { self.v += (self.to - self.v) * (1.0 - (-dt / self.tc).exp()); self.v } }

// ---------------------------------------------------------------- audio thread
#[derive(Clone, Copy)] struct Shot { buf: usize, gain: f32, rate: f32, pan: f32, /// seconds from now
    delay: f32, wet: f32, low: f32 }
struct Voice { s: Shot, pos: f64, wait: f32, filter: Option<Biquad> }
/// Slowly changing settings, sent once a frame.
#[derive(Clone, Copy)] struct Roll { wood: f32, metal: f32, tc: f32, rate: f32, low: [f32; 2], rush: f32, rush_hz: f32 }
enum Msg { Shot(Shot), Roll(Roll), Mute(bool), /// everything, effects, rolling and wind
    Volume([f32; 3]) }
struct Deck { src: usize, pos: f64, low: Biquad, conv: Convolver, high: Biquad, gain: Knob, hz: Knob, rate: Knob }
struct Mixer { rx: mpsc::Receiver<Msg>, bufs: Arc<Vec<Vec<f32>>>, fs: f32, voices: Vec<Voice>, decks: [Deck; 2], wind: [usize; 2], wind_pos: f64, wind_gain: Knob, wind_low: [Biquad; 2], rush: Knob, rush_hz: Knob, rush_band: [Biquad; 2], air: [Convolver; 2], mute: Knob, volume: [Knob; 3], env: f32, quiet_in: f32, out: Vec<[f32; 2]>, at: usize }
fn at(b: &[f32], p: f64, wrap: bool) -> f32 { let i = p as usize; let f = (p - i as f64) as f32; let n = b.len(); let g = |i: usize| if wrap { b[i % n] } else { b.get(i).copied().unwrap_or(0.0) }; g(i) * (1.0 - f) + g(i + 1) * f }
/// Output level in dB of the limiter: threshold -9, knee 6, ratio 12.
fn squash(db: f32) -> f32 { let d = db + 9.0; let k = 1.0 / 12.0 - 1.0; if d <= 0.0 { db } else if d < 6.0 { db + k * d * d / 12.0 } else { db + k * (d - 3.0) } }
impl Mixer {
    fn block(&mut self) {
        while let Ok(m) = self.rx.try_recv() { match m {
            Msg::Shot(s) => if self.voices.len() <= 26 && s.gain >= 0.004 { self.voices.push(Voice { pos: 0.0, wait: s.delay.max(0.0), filter: (s.low > 0.0).then(|| Biquad::new(Pass::Low, s.low, 0.4, self.fs)), s }) },
            Msg::Roll(r) => { self.quiet_in = 0.25; for (i, g) in [r.wood, r.metal].into_iter().enumerate() { let d = &mut self.decks[i]; d.gain.to = g; d.gain.tc = r.tc; d.rate.to = r.rate; d.hz.to = r.low[i] } self.rush.to = r.rush; self.rush.tc = 0.18; self.rush_hz.to = r.rush_hz; self.rush_hz.tc = 0.2 }
            Msg::Volume(v) => for (k, v) in self.volume.iter_mut().zip(v) { k.to = v; k.tc = 0.03 },
            Msg::Mute(m) => { self.mute.to = if m { 0.0 } else { 1.0 }; self.mute.tc = 0.03 }
        } }
        let dt = 1.0 / self.fs; let span = BLOCK as f32 * dt; self.quiet_in -= span; if self.quiet_in < 0.0 { for d in &mut self.decks { d.gain.to = 0.0; d.gain.tc = 0.05 } self.rush.to = 0.0; self.rush.tc = 0.1 } // paused: only the air remains
        let [master, effects, ambience] = [0, 1, 2].map(|i| self.volume[i].next(span)); let mut dry = [[0f32; 2]; BLOCK]; let mut wet = [[0f32; BLOCK]; 2]; let bufs = self.bufs.clone(); let k = (sound::FS / self.fs as f64) as f32;
        self.voices.retain_mut(|v| { let b = &bufs[v.s.buf]; let (l, r) = if v.s.pan == 0.0 { (1.0, 1.0) } else { let (s, c) = ((v.s.pan + 1.0) * PI / 4.0).sin_cos(); (c, s) };
            for i in 0..BLOCK { if v.wait > 0.0 { v.wait -= dt; continue } if v.pos >= b.len() as f64 { return false } let mut x = at(b, v.pos, false); if let Some(f) = &mut v.filter { x = f.run(x) } x *= v.s.gain * effects; v.pos += (v.s.rate * k) as f64; dry[i][0] += x * l; dry[i][1] += x * r; wet[0][i] += x * l * v.s.wet; wet[1][i] += x * r * v.s.wet } true });
        for d in &mut self.decks { let hz = d.hz.next(span); d.low.tune(Pass::Low, hz, 0.5, self.fs); let rate = (d.rate.next(span) * k) as f64; let b = &bufs[d.src]; let mut x = [0f32; BLOCK]; for x in &mut x { *x = d.low.run(at(b, d.pos, true)) * d.gain.next(dt) * ambience; d.pos = (d.pos + rate) % b.len() as f64 }
            let y = d.conv.run(&x); for i in 0..BLOCK { let y = d.high.run(y[i]); for c in 0..2 { dry[i][c] += y; wet[c][i] += y * 0.05 } } }
        let hz = self.rush_hz.next(span); for b in &mut self.rush_band { b.tune(Pass::Band, hz, 0.6, self.fs) } let rate = sound::WIND_FS / self.fs as f64;
        for d in &mut dry { let (g, r) = (self.wind_gain.next(dt), self.rush.next(dt)); for c in 0..2 { let x = at(&bufs[self.wind[c]], self.wind_pos, true); d[c] += (self.wind_low[c].run(x) * g + self.rush_band[c].run(x) * r) * ambience } self.wind_pos = (self.wind_pos + rate) % bufs[self.wind[0]].len() as f64 }
        let air = [self.air[0].run(&wet[0]), self.air[1].run(&wet[1])]; let makeup = 10f32.powf(-squash(0.0) * 0.6 / 20.0); let (up, down) = (1.0 - (-dt / 0.002).exp(), 1.0 - (-dt / 0.16).exp());
        self.out.clear(); for i in 0..BLOCK { let x = [0, 1].map(|c| (dry[i][c] + air[c][i]) * 1.45); let p = x[0].abs().max(x[1].abs()); self.env += (p - self.env) * if p > self.env { up } else { down }; let db = 20.0 * self.env.max(1e-5).log10(); let g = 10f32.powf((squash(db) - db) / 20.0) * makeup * 0.72 * self.mute.next(dt) * master;
            self.out.push(x.map(|v| { let v = v * g; let a = v.abs(); v.signum() * if a < 0.6 { a } else { 0.6 + 0.29 * ((a - 0.6) / 0.29).tanh() } })) } self.at = 0; // soft ceiling at about -1 dBFS
    }
    fn next(&mut self) -> [f32; 2] { if self.at >= self.out.len() { self.block() } self.at += 1; self.out[self.at - 1] }
}

// ---------------------------------------------------------------- game side
#[derive(Clone)] struct Set { gap: Vec<usize>, rivet: Vec<usize>, squeak: Vec<usize>, claws: Vec<usize>, creak: Vec<usize>, land: [usize; 2], hop: [usize; 2], crash: [usize; 2], bird: usize, fall: usize, checkpoint: usize, win: usize, click: usize }
/// What the wheel is doing, once a frame.
#[derive(Clone, Copy)] pub struct Now { pub speed: f64, pub mat: Mat, pub grounded: bool, pub panic: f64, pub lean: f64, pub riding: bool, pub falling: bool, /// 0 to 1, in front of a fan
    pub wind: f64 }
pub struct Audio { tx: mpsc::Sender<Msg>, _stream: cpal::Stream, s: Set, r: Rng, mat: Mat, dist: f64, gap: f64, rivet: f64, claw: f64, t: f64, creak: f64, bird: f64, squeak: f64 }
/// The sounds, ready to play; slow enough to build that it belongs on a loading thread.
pub struct Sounds { bufs: Vec<Vec<f32>>, s: Set, roll: [usize; 2], wind: [usize; 2], ir: [Vec<f32>; 2], air: [Vec<f32>; 2] }
impl Sounds {
    pub fn build() -> Self {
        let b = Bank::synthesise(); let mut bufs = vec![]; let mut one = |v: Vec<f32>| { bufs.push(v); bufs.len() - 1 };
        let s = Set { gap: b.gap.into_iter().map(&mut one).collect(), rivet: b.rivet.into_iter().map(&mut one).collect(), squeak: b.squeak.into_iter().map(&mut one).collect(), claws: b.claws.into_iter().map(&mut one).collect(), creak: b.creak.into_iter().map(&mut one).collect(), land: [one(b.land_wood), one(b.land_metal)], hop: [one(b.hop_wood), one(b.hop_metal)], crash: [one(b.crash_wood), one(b.crash_metal)], bird: one(b.bird), fall: one(b.fall), checkpoint: one(b.checkpoint), win: one(b.win), click: one(b.click) };
        let roll = [one(b.roll_wood), one(b.roll_metal)]; let wind = b.wind.map(&mut one); Sounds { bufs, s, roll, wind, ir: [b.ir_wood, b.ir_metal], air: b.air }
    }
}
impl Audio {
    /// None when the computer has no usable sound output; the game then plays silently.
    pub fn start(sounds: Sounds, muted: bool, volumes: [f32; 3]) -> Option<Self> {
        let dev = cpal::default_host().default_output_device()?; let cfg = dev.default_output_config().ok()?; if cfg.sample_format() != cpal::SampleFormat::F32 { return None } let ch = cfg.channels() as usize; let fs = cfg.sample_rate() as f32; let (tx, rx) = mpsc::channel();
        let tw: Arc<Vec<C>> = Arc::new((0..FFT / 2).map(|i| { let (s, c) = (-2.0 * std::f64::consts::PI * i as f64 / FFT as f64).sin_cos(); [c as f32, s as f32] }).collect()); let conv = |ir: &[f32]| Convolver::new(&stretch(ir, sound::FS, fs as f64), &tw); let Sounds { bufs, s, roll, wind, ir, air } = sounds;
        let deck = |i: usize| Deck { src: roll[i], pos: 0.0, low: Biquad::new(Pass::Low, 800.0, 0.5, fs), conv: conv(&ir[i]), high: Biquad::new(Pass::High, 105.0, 0.6, fs), gain: Knob::new(0.0), hz: Knob::new(800.0), rate: Knob::new(0.3) };
        let mut m = Mixer { rx, bufs: Arc::new(bufs), fs, voices: vec![], decks: [deck(0), deck(1)], wind, wind_pos: 0.0, wind_gain: Knob { v: 0.0, to: 0.12, tc: 1.2 }, wind_low: [Biquad::new(Pass::Low, 900.0, 0.3, fs); 2], rush: Knob::new(0.0), rush_hz: Knob::new(700.0), rush_band: [Biquad::new(Pass::Band, 700.0, 0.6, fs); 2], air: [conv(&air[0]), conv(&air[1])], mute: Knob::new(if muted { 0.0 } else { 1.0 }), volume: volumes.map(Knob::new), env: 0.0, quiet_in: 0.0, out: vec![], at: 0 };
        let stream = dev.build_output_stream(&cfg.config(), move |data: &mut [f32], _: &_| for f in data.chunks_exact_mut(ch) { let s = m.next(); for (i, o) in f.iter_mut().enumerate() { *o = if ch == 1 { (s[0] + s[1]) * 0.5 } else { s.get(i).copied().unwrap_or(0.0) } } }, |e| eprintln!("sound output: {e}"), None).ok()?; stream.play().ok()?;
        Some(Audio { tx, _stream: stream, s, r: Rng::new(7), mat: Mat::Wood, dist: 0.0, gap: 0.5, rivet: 0.3, claw: 0.0, t: 0.0, creak: 3.0, bird: 7.0, squeak: 0.0 })
    }
    fn send(&self, m: Msg) { let _ = self.tx.send(m); } // fails only once the sound device is gone
    pub fn volume(&self, v: [f32; 3]) { self.send(Msg::Volume(v)) }
    pub fn mute(&self, m: bool) { self.send(Msg::Mute(m)) }
    fn vary(&mut self, k: f64) -> f64 { 1.0 + (self.r.next() * 2.0 - 1.0) * k }
    fn pick(&mut self, v: fn(&Set) -> &Vec<usize>) -> usize { let i = self.r.next(); let v = v(&self.s); v[(i * v.len() as f64) as usize] }
    #[allow(clippy::too_many_arguments)]
    fn shot(&self, buf: usize, gain: f64, rate: f64, pan: f64, delay: f64, wet: f64, low: f64) { self.send(Msg::Shot(Shot { buf, gain: gain as f32, rate: rate as f32, pan: pan as f32, delay: delay as f32, wet: wet as f32, low: low as f32 })) }
    fn call(&mut self, gain: f64, k: f64, up: f64, delay: f64, wet: f64) { let (b, r) = (self.pick(|s| &s.squeak), self.vary(k) * up); self.shot(b, gain, r, 0.0, delay, wet, 0.0) }
    pub fn play(&mut self, c: Cue) {
        let i = |m: Mat| (m == Mat::Metal) as usize; let two = |m: Mat, w: f64, s: f64| if m == Mat::Metal { s } else { w };
        match c {
            Cue::Hop(m) => { let r = self.vary(0.05); self.shot(self.s.hop[i(m)], two(m, 0.5, 0.3), r, 0.0, 0.0, 0.05, 0.0); if self.r.next() < 0.3 { self.call(0.05, 0.06, 1.05, 0.03, 0.1) } }
            Cue::Land { gain, mat } => { let r = self.vary(0.05); self.shot(self.s.land[i(mat)], two(mat, 1.25, 0.7) * gain, r, 0.0, 0.0, two(mat, 0.08, 0.16), 0.0); let b = self.pick(|s| &s.claws); self.shot(b, 0.12 * gain, 0.9, 0.0, 0.05, 0.0, 0.0) }
            Cue::Crash(m) => { let r = self.vary(0.04); self.shot(self.s.crash[i(m)], two(m, 1.05, 0.62), r, 0.0, 0.0, 0.12, 0.0); self.call(0.1, 0.07, 1.0, 0.05, 0.14); if self.r.next() < 0.6 { self.call(0.06, 0.08, 1.08, 0.42, 0.14) } }
            Cue::Fall => { let r = self.vary(0.03); self.shot(self.s.fall, 0.21, r, 0.0, 0.0, 0.3, 0.0) } Cue::Bounce => { let r = self.vary(0.03); self.shot(self.s.hop[1], 0.75, 0.62 * r, 0.0, 0.0, 0.2, 0.0); self.shot(self.s.land[0], 0.5, 1.3, 0.0, 0.0, 0.05, 0.0); self.call(0.12, 0.05, 1.1, 0.12, 0.12) }
            Cue::Boing => { let r = self.vary(0.04); self.shot(self.s.hop[1], 0.8, 0.85 * r, 0.0, 0.0, 0.15, 0.0); self.shot(self.s.hop[0], 0.6, 1.5 * r, 0.0, 0.03, 0.05, 0.0); self.call(0.1, 0.05, 1.15, 0.08, 0.1) }
            Cue::Crack => { let (b, r) = (self.pick(|s| &s.creak), self.vary(0.1)); self.shot(b, 0.30, 1.35 * r, 0.0, 0.0, 0.1, 0.0); self.shot(self.s.crash[0], 0.16, 1.5 * r, 0.0, 0.02, 0.06, 0.0) }
            Cue::Squelch(g) => { let r = self.vary(0.08); self.shot(self.s.land[0], 0.85 * g, 0.55 * r, 0.0, 0.0, 0.03, 700.0); self.shot(self.s.hop[0], 0.45 * g, 0.6 * r, 0.0, 0.05, 0.0, 900.0) }
            Cue::Shot(g) => { let r = self.vary(0.05); self.shot(self.s.crash[0], 1.1 * g, 0.5 * r, 0.0, 0.0, 0.35, 1100.0); self.shot(self.s.land[1], 0.35 * g, 0.7 * r, 0.0, 0.0, 0.2, 0.0) }
            Cue::Boost => { let r = self.vary(0.04); self.shot(self.s.fall, 0.30, 1.9 * r, 0.0, 0.0, 0.2, 0.0); self.call(0.12, 0.05, 1.2, 0.06, 0.1) } Cue::Thrill => { let r = self.vary(0.03); self.shot(self.s.checkpoint, 0.12, 1.5 * r, 0.0, 0.0, 0.15, 0.0) }
            Cue::Snap(g) => { let r = self.vary(0.05); self.shot(self.s.crash[1], 0.8 * g, 1.7 * r, 0.0, 0.0, 0.10, 0.0); self.shot(self.s.hop[1], 0.7 * g, 1.9 * r, 0.0, 0.01, 0.05, 0.0) }
            Cue::Slam(m, g) => { let r = self.vary(0.05); self.shot(self.s.land[i(m)], 1.2 * g, 0.5 * r, 0.0, 0.0, 0.25, 1400.0); if m == Mat::Metal { self.shot(self.s.crash[1], 0.35 * g, 0.6 * r, 0.0, 0.0, 0.2, 0.0) } }
            Cue::Creak(g) => { let (b, r) = (self.pick(|s| &s.creak), self.vary(0.1)); self.shot(b, 0.5 * g, 1.6 * r, 0.0, 0.0, 0.15, 0.0) }
            Cue::Squeak(g) => self.call(0.13 * g, 0.08, 1.0, 0.0, 0.1), Cue::Checkpoint => self.shot(self.s.checkpoint, 0.24, 1.0, 0.0, 0.0, 0.3, 0.0), Cue::Win => self.shot(self.s.win, 0.68, 1.0, 0.0, 0.0, 0.24, 0.0), Cue::Click => { let r = self.vary(0.03); self.shot(self.s.click, 0.3, r, 0.0, 0.0, 0.02, 0.0) }
        }
    }
    /// Call every frame while the game runs; when calls stop, rolling fades and only the air remains.
    pub fn update(&mut self, dt: f64, n: Now) {
        self.t += dt; let v = n.speed.abs(); let on = n.grounded && !n.falling && v > 0.05; if n.mat != self.mat { self.mat = n.mat; self.gap = self.dist + 0.15; self.rivet = self.dist + 0.1 } let metal = self.mat == Mat::Metal; let k = v / 5.0;
        let amp = if on { (v.min(9.0) / 5.0).powf(0.85) * (1.0 + 0.35 * n.lean.abs()) } else { 0.0 }; let f = |x: f64| x as f32; // leaning loads the edge of the crust
        self.send(Msg::Roll(Roll { wood: f(if metal { 0.0 } else { amp * 0.016 }), metal: f(if metal { amp * 0.0125 } else { 0.0 }), tc: if on { 0.04 } else { 0.018 }, rate: f(k.clamp(0.14, 2.1)), low: [f(700.0 + 420.0 * v), f(900.0 + 720.0 * v)], rush: f(((v - 1.5) / 8.0).clamp(0.0, 1.0) * 0.2 + if n.grounded { 0.0 } else { 0.07 } + n.wind * 0.30), rush_hz: f(480.0 + 75.0 * v) }));
        // board gaps and rivets, placed at their exact moment inside this frame
        let (d0, step) = (self.dist, v * dt); self.dist += step; let c = k.clamp(0.05, 1.6);
        if on && step > 0.0 { let when = |d: f64| 0.012 + (d - d0) / step * dt;
            while self.gap < self.dist { if !metal { let (b, g, r) = (self.pick(|s| &s.gap), self.vary(0.22), self.vary(0.06)); self.shot(b, 0.34 * c.powf(0.7) * g, r * (0.96 + 0.05 * k.min(1.5)), 0.0, when(self.gap), 0.05, 1200.0 + 420.0 * v) } self.gap += 0.92 * if self.r.next() < 0.12 { 0.55 } else { self.vary(0.03) } }
            while self.rivet < self.dist { if metal { let (b, g, r) = (self.pick(|s| &s.rivet), self.vary(0.4), self.vary(0.04)); self.shot(b, 0.155 * c.powf(0.6) * g, r, 0.0, when(self.rivet), 0.08, 0.0) } self.rivet += if self.r.next() < 0.3 { 0.18 } else { 0.74 * self.vary(0.05) } }
        } else { self.gap = self.gap.max(self.dist + 0.2); self.rivet = self.rivet.max(self.dist + 0.15) }
        // claws step against the turning crust, and scrabble when it is about to go
        let p = n.panic.clamp(0.0, 1.0); if n.riding && n.grounded { self.claw += dt * (v * 0.75 + p * 15.0 + if v > 0.2 { 1.0 } else { 0.0 }); while self.claw > 1.0 { self.claw -= 1.0; let (b, g, r, pan, at) = (self.pick(|s| &s.claws), self.vary(0.4), self.vary(0.16), (self.r.next() - 0.5) * 0.3, self.r.next() * 0.02); self.shot(b, (0.022 + 0.075 * p) * g, r, pan, at, 0.0, 0.0) } }
        if p > 0.62 && self.t > self.squeak && n.riding { self.squeak = self.t + 0.75 + self.r.next() * 0.9; self.call(0.05 + 0.06 * p, 0.08, 1.0, 0.0, 0.08) }
        if self.t > self.creak { self.creak = self.t + 5.0 + self.r.next() * 8.0; let (b, g, r, pan) = (self.pick(|s| &s.creak), 0.035 + self.r.next() * 0.035, 0.75 + self.r.next() * 0.4, self.r.next() * 1.6 - 0.8); self.shot(b, g, r, pan, 0.0, 0.35, 1900.0) }
        if self.t > self.bird { self.bird = self.t + 17.0 + self.r.next() * 20.0; let (r, pan) = (0.94 + self.r.next() * 0.12, self.r.next() * 1.4 - 0.7); self.shot(self.s.bird, 0.011, r, pan, 0.0, 1.1, 5200.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn twiddles() -> Arc<Vec<C>> { Arc::new((0..FFT / 2).map(|i| { let (s, c) = (-2.0 * PI * i as f32 / FFT as f32).sin_cos(); [c, s] }).collect()) }
    #[test] fn convolution_matches_the_definition() {
        let mut r = Rng::new(3); let mut noise = |n: usize| (0..n).map(|_| r.next() as f32 - 0.5).collect::<Vec<_>>(); let (ir, x) = (noise(700), noise(BLOCK * 6)); let mut c = Convolver::new(&ir, &twiddles());
        let got: Vec<f32> = x.chunks(BLOCK).flat_map(|b| c.run(b.try_into().unwrap())).collect(); for (i, g) in got.iter().enumerate() { let want: f32 = (0..=i.min(ir.len() - 1)).map(|k| ir[k] * x[i - k]).sum(); assert!((g - want).abs() < 1e-3, "{i}: {g} vs {want}") }
    }
    #[test] fn limiter_curve_is_smooth_and_flattens() { assert_eq!(squash(-20.0), -20.0); assert!((squash(-3.001) - squash(-2.999)).abs() < 0.01, "{} {}", squash(-3.001), squash(-2.999)); assert!((squash(9.0) - squash(-3.0) - 1.0).abs() < 1e-3) }
}
