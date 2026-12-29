//! Every sound is synthesised from small physical models, ported from js/audio.js: contact pulses ring the modes of what they hit.
//! One random stream runs through the whole bank, so the order of the calls matters.
use std::f64::consts::{PI, TAU};
pub const FS: f64 = 44100.0; pub const WIND_FS: f64 = 22050.0;
const LOOP_N: usize = 689 * 256;
type Buf = Vec<f32>; type Mode = [f64; 3]; // Hz, T60 s, gain

struct Synth { seed: i64 }
fn buf(sec: f64) -> Buf { vec![0.0; (sec * FS).ceil() as usize] }
fn rnd_js(x: f64) -> i64 { (x + 0.5).floor() as i64 }
fn add(b: &mut f32, v: f64) { *b = (*b as f64 + v) as f32 }
fn peak(x: &[f32]) -> f64 { x.iter().fold(0.0, |m, v| m.max((*v as f64).abs())) }
fn ring(y: &mut [f32], x: &[f32], modes: &[Mode]) {
    let end = x.iter().rposition(|v| *v != 0.0).map_or(0, |i| i + 1);
    for &[f, t, g] in modes {
        if f > FS * 0.46 { continue } let r = (-6.91 / (t * FS)).exp(); let w = TAU * f / FS; let (a, b, k) = (2.0 * r * w.cos(), r * r, g * w.sin()); let (mut y1, mut y2) = (0.0f64, 0.0f64);
        for (i, out) in y.iter_mut().enumerate() { let v = a * y1 - b * y2 + if i < end { x[i] as f64 } else { 0.0 } * k; y2 = y1; y1 = v; add(out, v); if i > end && i & 255 == 0 && v.abs() + y2.abs() < 1e-6 { break } }
    }
}
/// Half-sine-squared contact pulse: short = hard contact = bright.
fn hit(x: &mut [f32], at: f64, ms: f64, amp: f64) { let n = rnd_js(ms * FS / 1000.0).max(2); let o = rnd_js(at * FS); for i in 0..n { if o + i >= x.len() as i64 { break } let s = (PI * i as f64 / n as f64).sin(); if o + i >= 0 { add(&mut x[(o + i) as usize], amp * s * s * (30.0 / n as f64)) } } }
fn highpass(x: &mut [f32], hz: f64) { let k = 1.0 - (-TAU * hz / FS).exp(); let mut l = 0.0; for v in x { l += k * (*v as f64 - l); add(v, -l) } }
/// Normalise, and leave no step at either end.
fn finish(mut x: Buf, level: f64, fade_ms: f64) -> Buf {
    let m = peak(&x); let g = if m > 0.0 { level / m } else { 0.0 }; for v in &mut x { *v = (*v as f64 * g) as f32 }
    let (len, n) = (x.len(), (rnd_js(fade_ms * FS / 1000.0) as usize).min(x.len())); for i in 0..n { let v = &mut x[len - 1 - i]; *v = (*v as f64 * (i as f64 / n as f64)) as f32 } x[0] = 0.0; x
}
fn rms_to(mut x: Buf, r: f64) -> Buf { let s: f64 = x.iter().map(|v| *v as f64 * *v as f64).sum(); let l = (s / x.len() as f64).sqrt(); let g = r / if l == 0.0 { 1.0 } else { l }; for v in &mut x { *v = (*v as f64 * g) as f32 } x }
fn bump(k: f64, a: f64, b: f64) -> f64 { (k / a).min(1.0) * ((1.0 - k) / b).min(1.0) }
const CHEESE: [Mode; 3] = [[92.0, 0.07, 0.4], [178.0, 0.045, 0.6], [330.0, 0.025, 0.5]]; // a dense, slightly soft wheel: thud, no ring

impl Synth {
    fn rnd(&mut self) -> f64 { self.seed = (self.seed * 16807) % 2147483647; self.seed as f64 / 2147483647.0 }
    fn rr(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.rnd() }
    fn white(&mut self) -> f64 { self.rnd() * 2.0 - 1.0 }
    fn burst(&mut self, x: &mut [f32], at: f64, sec: f64, amp: f64, hp: f64, lp: f64) {
        let (o, n) = (rnd_js(at * FS) as usize, rnd_js(sec * FS) as usize); let (mut l, mut h) = (0.0, 0.0);
        for i in 0..n { if o + i >= x.len() { break } let e = (1.0 - i as f64 / n as f64).powi(2) * (i as f64 / (0.0006 * FS)).min(1.0); l += lp * (self.white() - l); h += hp * (l - h); add(&mut x[o + i], amp * e * if hp != 0.0 { l - h } else { l }) }
    }
    /// Periodic coloured noise that wraps without a seam.
    fn noise_loop(&mut self, n: usize, tilt: f64) -> Buf {
        let mut y = vec![0.0f32; n];
        for o in 0..9 { let step = 1usize << o; let v: Buf = (0..n.div_ceil(step)).map(|_| self.white() as f32).collect(); let m = v.len(); let g = (step as f64).powf(tilt);
            for (i, out) in y.iter_mut().enumerate() { let p = i as f64 / step as f64; let a = p.floor(); let k = p - a; let a = a as usize; add(out, g * (v[a % m] as f64 * (1.0 - k) + v[(a + 1) % m] as f64 * k)) } }
        y
    }
    #[allow(clippy::too_many_arguments)]
    fn whistle(&mut self, y: &mut [f32], at: f64, dur: f64, f: impl Fn(f64) -> f64, amp: impl Fn(f64) -> f64, harm: &[f64]) {
        let (o, n) = (rnd_js(at * FS) as usize, rnd_js(dur * FS) as usize); let mut p = self.rnd() * TAU; let mut j = 0.0;
        for i in 0..n { if o + i >= y.len() { break } let k = i as f64 / n as f64; j += (self.white() - j) * 0.02; let fr = f(k) * (1.0 + j * 0.05); p += TAU * fr / FS;
            let v: f64 = harm.iter().enumerate().filter(|(h, _)| fr * (*h as f64 + 1.0) < FS * 0.45).map(|(h, a)| a * (p * (h as f64 + 1.0)).sin()).sum(); add(&mut y[o + i], v * amp(k) * (1.0 + j * 0.5)) }
    }
    /// Hollow boards on beams: air cavity and board bending modes, quickly damped.
    fn wood(&mut self, f1: f64, k: f64) -> Vec<Mode> {
        let mut m = vec![[f1 * 0.62, 0.16 * k, 0.3], [f1 * 0.8, 0.15 * k, 0.35]];
        for (r, g) in [(1.0, 0.8), (2.76, 1.5), (5.4, 1.5), (8.93, 1.15), (13.3, 0.75), (18.6, 0.45)] { let f = f1 * r; m.push([f, (0.16 / (1.0 + f / 1500.0)) * k, g]); m.push([f * self.rr(1.12, 1.26), (0.13 / (1.0 + f / 1500.0)) * k, g * 0.7]) }
        for _ in 0..8 { m.push([self.rr(420.0, 2600.0), 0.04 * k, 0.45]) } m
    }
    /// Riveted steel plate, light damping that grows with frequency.
    fn plate(&mut self, k: f64, top: f64, scale: f64) -> Vec<Mode> {
        let mut m = vec![];
        for i in 1..26 { for j in 1..21 { let (i, j) = (i as f64, j as f64); let f = 9.4 * scale * ((i / 0.5).powi(2) + (j / 0.4).powi(2)); if !(110.0..=top).contains(&f) { continue }
            let g = ((i * 1.13).sin() * (j * 0.87).sin()).abs(); if g < 0.32 && f > 900.0 { continue }
            m.push([f * self.rr(0.992, 1.008), k * 1.7 / (1.0 + f / 1500.0), g * (0.45 + 0.9 * (-(((f / 720.0).log2()) / 1.7).powi(2)).exp()) / (1.0 + f / 5200.0)]) } } m
    }
    fn gap(&mut self, i: usize) -> Buf { let (mut x, mut y) = (buf(0.34), buf(0.34)); let d = self.rr(0.007, 0.012); hit(&mut x, 0.001, 1.4, 0.45); hit(&mut x, 0.001 + d, 0.9, 1.0); self.burst(&mut x, 0.001 + d, 0.01, 0.25, 0.0, 0.35);
        ring(&mut y, &x, &self.wood([118.0, 126.0, 135.0, 143.0, 152.0, 161.0][i], 1.0)); ring(&mut y, &x, &CHEESE); finish(y, 0.8, 12.0) }
    fn rivet(&mut self, i: usize) -> Buf { let (mut x, mut y) = (buf(0.7), buf(0.7)); hit(&mut x, 0.001, 0.32, 0.7); hit(&mut x, 0.001 + self.rr(0.012, 0.02), 0.5, 0.5);
        ring(&mut y, &x, &self.plate(0.5, 9000.0, [1.2, 1.28, 1.36, 1.45, 1.52][i])); let m = [[self.rr(2900.0, 3500.0), 0.16, 1.1], [self.rr(4600.0, 5600.0), 0.1, 0.8]]; ring(&mut y, &x, &m); highpass(&mut y, 260.0); finish(y, 0.8, 12.0) }
    fn land_wood(&mut self) -> Buf { let (mut x, mut y) = (buf(0.9), buf(0.9)); hit(&mut x, 0.002, 1.7, 1.0); hit(&mut x, 0.0035, 0.55, 0.5); self.burst(&mut x, 0.003, 0.022, 0.5, 0.0, 0.45); hit(&mut x, 0.128, 1.2, 0.34); hit(&mut x, 0.205, 1.0, 0.14);
        ring(&mut y, &x, &self.wood(108.0, 1.5)); ring(&mut y, &x, &[[62.0, 0.17, 0.75], [88.0, 0.15, 0.6], [92.0, 0.07, 0.5], [178.0, 0.045, 0.6]]); self.burst(&mut y, 0.01, 0.09, 0.03, 0.3, 0.6); finish(y, 0.92, 12.0) }
    fn land_metal(&mut self) -> Buf { let (mut x, mut y) = (buf(2.6), buf(2.6)); hit(&mut x, 0.002, 1.5, 1.0); hit(&mut x, 0.003, 0.5, 0.35); hit(&mut x, 0.118, 1.1, 0.3); hit(&mut x, 0.19, 0.9, 0.13);
        ring(&mut y, &x, &self.plate(1.35, 8200.0, 1.18)); ring(&mut y, &x, &[[64.0, 0.45, 0.7], [97.0, 0.5, 0.6], [178.0, 0.045, 0.7]]);
        for i in 0..9 { let i = i as f64; let at = 0.02 + i * self.rr(0.014, 0.03); self.burst(&mut y, at, 0.006, 0.05 * (1.0 - i / 10.0), 0.5, 0.9) } finish(y, 0.92, 200.0) }
    fn hop_wood(&mut self) -> Buf { let (mut x, mut y, mut a) = (buf(0.24), buf(0.24), buf(0.24)); hit(&mut x, 0.004, 1.6, 0.9); ring(&mut y, &x, &self.wood(150.0, 0.7)); for i in 0..5 { self.burst(&mut y, 0.002 + i as f64 * 0.011, 0.007, 0.16, 0.45, 0.8) }
        self.burst(&mut a, 0.01, 0.2, 0.5, 0.02, 0.09); for (y, a) in y.iter_mut().zip(&a) { add(y, *a as f64) } finish(y, 0.7, 12.0) }
    fn hop_metal(&mut self) -> Buf { let (mut x, mut y) = (buf(0.8), buf(0.8)); hit(&mut x, 0.004, 1.2, 0.6); ring(&mut y, &x, &self.plate(0.6, 5200.0, 1.3)); let m = peak(&y); for i in 0..5 { self.burst(&mut y, 0.002 + i as f64 * 0.011, 0.007, m * 0.9, 0.45, 0.8) } finish(y, 0.7, 120.0) }
    /// The wheel topples, thuds and flutters down on its face; crumbs skitter.
    fn crash(&mut self, metal: bool) -> Buf {
        let l = if metal { 2.6 } else { 1.9 }; let (mut x, mut y) = (buf(l), buf(l)); let (mut t, mut a, mut gap) = (0.003, 1.0, 0.23);
        for _ in 0..5 { hit(&mut x, t, if metal { 1.1 } else { 1.5 }, a); self.burst(&mut x, t + 0.002, 0.02, a * 0.25, 0.0, 0.2); t += gap * self.rr(0.85, 1.1); gap *= 0.72; a *= 0.6 }
        gap = 0.075; a = 0.34; while gap > 0.017 && t < 1.5 { hit(&mut x, t, if metal { 0.9 } else { 1.4 }, a * self.rr(0.7, 1.1)); t += gap; gap *= 0.89; a *= 0.93 }
        let modes = if metal { self.plate(0.85, 6800.0, 1.24) } else { self.wood(116.0, 1.25) }; ring(&mut y, &x, &modes); ring(&mut y, &x, &[[70.0, 0.14, 0.6], [178.0, 0.045, 0.8], [330.0, 0.025, 0.5]]); let m = peak(&y);
        for _ in 0..34 { let at = 0.02 + self.rnd().powf(1.6) * 1.1; let sec = self.rr(0.003, 0.008); let amp = m * self.rr(0.015, 0.06); let lp = self.rr(0.5, 0.95); self.burst(&mut y, at, sec, amp, 0.4, lp) } finish(y, 0.92, 150.0)
    }
    /// Mouse calls: 3 to 6 kHz chirps with a fast wobble.
    fn squeak(&mut self, i: usize) -> Buf {
        let v: &[[f64; 5]] = [&[[0.0, 0.085, 3300.0, 1500.0, 0.9]][..], &[[0.0, 0.06, 4300.0, 900.0, 0.8], [0.085, 0.09, 3900.0, 1500.0, 1.0]], &[[0.0, 0.13, 3700.0, 2000.0, 1.0]], &[[0.0, 0.05, 4600.0, -900.0, 0.7], [0.07, 0.05, 4500.0, -900.0, 0.8], [0.14, 0.07, 4100.0, 1200.0, 1.0]], &[[0.0, 0.11, 3000.0, 1700.0, 1.0], [0.15, 0.06, 4200.0, -600.0, 0.5]]][i];
        let (mut y, mut b) = (buf(0.46), buf(0.46)); for &[at, d, f, up, a] in v { self.whistle(&mut y, 0.004 + at, d, |k| f + up * (PI * (k * 1.25).min(1.0)).sin() + 90.0 * (k * d * TAU * 62.0).sin(), |k| a * bump(k, 0.12, 0.45) * (0.8 + 0.2 * (k * d * TAU * 95.0).sin()), &[1.0, 0.3, 0.1, 0.04]) }
        self.burst(&mut b, 0.004, 0.12, 0.05, 0.4, 0.8); for (y, b) in y.iter_mut().zip(&b) { add(y, *b as f64) } finish(y, 0.6, 20.0)
    }
    fn claws(&mut self, i: usize) -> Buf { let (mut y, mut z) = (buf(0.07), buf(0.07)); for k in 0..4 + i % 2 { let at = 0.001 + k as f64 * self.rr(0.004, 0.009); let (sec, amp, lp) = (self.rr(0.002, 0.005), self.rr(0.4, 1.0), self.rr(0.6, 0.95)); self.burst(&mut y, at, sec, amp, 0.4, lp) }
        let m = [[self.rr(1500.0, 2100.0), 0.012, 0.5], [self.rr(3200.0, 4200.0), 0.008, 0.6]]; ring(&mut z, &y, &m); for (z, y) in z.iter_mut().zip(&y) { add(z, *y as f64 * 0.35) } finish(z, 0.6, 12.0) }
    fn creak(&mut self) -> Buf { let l = self.rr(0.5, 1.1); let (mut x, mut y) = (buf(l), buf(l)); let mut t = 0.02; let f = self.rr(26.0, 48.0); let to = self.rr(50.0, 110.0);
        while t < l - 0.12 { let k = t / l; hit(&mut x, t, 0.8, bump(k, 0.3, 0.5) * self.rr(0.5, 1.0)); t += 1.0 / ((f + (to - f) * k) * self.rr(0.86, 1.16)) }
        let b = self.rr(0.8, 1.25); ring(&mut y, &x, &[[310.0 * b, 0.05, 1.0], [540.0 * b, 0.05, 1.1], [870.0 * b, 0.035, 0.9], [1390.0 * b, 0.025, 0.5], [2200.0 * b, 0.015, 0.2]]); finish(y, 0.5, 60.0) }
    fn bird(&mut self) -> Buf { let mut y = buf(2.2); self.whistle(&mut y, 0.02, 0.75, |k| 3150.0 - 850.0 * k.powf(1.4), |k| bump(k, 0.12, 0.4), &[1.0, 0.12]);
        self.whistle(&mut y, 0.86, 1.05, |k| 2750.0 - 420.0 * k + 150.0 * (k * TAU * 9.5).sin(), |k| 0.7 * bump(k, 0.1, 0.7) * (0.65 + 0.35 * (k * TAU * 9.5).sin()), &[1.0, 0.1]); finish(y, 0.5, 40.0) }
    /// A heavy log parting the air, chain ticking.
    fn whoosh(&mut self) -> Buf { let mut y = buf(0.95); let n = y.len(); let (mut a, mut b) = (0.0, 0.0);
        for (i, y) in y.iter_mut().enumerate() { let k = i as f64 / n as f64; let e = (-((k - 0.46) / 0.17).powi(2)).exp(); let w = 2.0 * (PI * (170.0 + 620.0 * e) / FS).sin(); let x = self.white(); a += w * b; b += w * (x - a - 0.75 * b); *y = ((b + a * 0.7) * e) as f32 }
        let m = peak(&y); let (mut x, mut z) = (buf(0.95), buf(0.95)); for i in 0..4 { hit(&mut x, 0.3 + i as f64 * self.rr(0.05, 0.09), 0.4, 0.5) } ring(&mut z, &x, &[[2350.0, 0.05, 1.0], [3720.0, 0.04, 0.8], [5180.0, 0.03, 0.5]]); let q = peak(&z); for (y, z) in y.iter_mut().zip(&z) { add(y, *z as f64 / q * m * 0.1) } finish(y, 0.8, 60.0) }
    /// Dropping away: wind rises, then fades; the mouse calls once.
    fn fall(&mut self) -> Buf { let mut y = buf(2.7); let n = y.len(); let (mut a, mut b, mut a2, mut b2) = (0.0, 0.0, 0.0, 0.0);
        for (i, y) in y.iter_mut().enumerate() { let k = i as f64 / n as f64; let e = (k / 0.16).min(1.0) * (1.0 - k).powf(1.5); let x = self.white(); self.rnd(); // the original draws a second, unused number here
            let w = 2.0 * (PI * (420.0 + 520.0 * (k * 2.2).min(1.0) + 60.0 * (k * 21.0).sin()) / FS).sin(); a += w * b; b += w * (x - a - 0.5 * b);
            let w2 = 2.0 * (PI * (900.0 + 700.0 * (k * 1.8).min(1.0) - 260.0 * k + 50.0 * (k * 33.0).sin()) / FS).sin(); a2 += w2 * b2; b2 += w2 * (x - a2 - 0.045 * b2); *y = ((b * 0.55 + b2 * 0.11) * e) as f32 }
        let m = peak(&y); self.whistle(&mut y, 0.1, 1.25, |k| 4300.0 - 2100.0 * k.powf(0.8) + 130.0 * (k * TAU * 14.0).sin(), |k| m * 0.5 * (k / 0.05).min(1.0) * (1.0 - k).powf(1.7), &[1.0, 0.25, 0.08]); finish(y, 0.8, 200.0) }
    /// Roughness of a dry crust; the wheel is not quite round, so it breathes once per turn.
    fn excite(&mut self, metal: bool) -> Buf {
        let sec = LOOP_N as f64 / FS; let mut y = self.noise_loop(LOOP_N, if metal { 0.05 } else { 0.12 }); for (i, y) in y.iter_mut().enumerate() { let p = i as f64 / LOOP_N as f64 * TAU; *y = (*y as f64 * (0.16 * (0.78 + 0.2 * (p * 6.0).sin() + 0.12 * (p * 6.0 * 3.0 + 1.0).sin() + 0.1 * (p * 2.0 + 2.0).sin()))) as f32 }
        for _ in 0..if metal { 260 } else { 210 } { let at = self.rnd() * (sec - 0.01); let a = self.rr(0.2, 1.0).powi(2) * if metal { 1.1 } else { 1.5 }; hit(&mut y, at, if metal { 0.25 } else { 0.7 }, a) }
        if metal { for i in 0..168 { let at = (i as f64 + self.rr(-0.06, 0.06) + 0.1) / 168.0 * sec; let a = self.rr(0.55, 1.0); hit(&mut y, at, 0.35, a) } } rms_to(y, 0.12) // grating bars: the buzz
    }
    /// One of two decorrelated channels of gusting air with a faint rope hum.
    fn wind(&mut self, c: f64) -> Buf {
        let fs = WIND_FS; let n = 1120 * 256; let x = self.noise_loop(n, 0.42); let mut y = vec![0.0f32; n]; let kh = 1.0 - (-TAU * 130.0 / fs).exp(); let (mut a, mut b, mut l, mut l2, mut h, mut h2) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for j in -(fs as i64)..n as i64 { let i = (j + n as i64) as usize % n; let p = i as f64 / n as f64 * TAU; let g = 0.55 + 0.26 * (p * 2.0 + c * 0.7).sin() + 0.16 * (p * 5.0 + 1.3 + c).sin() + 0.1 * (p * 11.0 + 4.0).sin(); // a second of run-in keeps the seam silent
            let kl = 1.0 - (-TAU * (240.0 + 560.0 * g) / fs).exp(); let w = 2.0 * (PI * (560.0 + 190.0 * g + 40.0 * (p * 7.0 + c * 2.0).sin()) / fs).sin(); let x = x[i] as f64; l += kl * (x - l); l2 += kl * (l - l2); a += w * b; b += w * (x - a - 0.05 * b);
            let mut v = l2 * g + b * 0.012 * g * g; h += kh * (v - h); v -= h; h2 += kh * (v - h2); y[i] = (v - h2) as f32 } rms_to(y, 0.12)
    }
    /// Open sky: a few soft returns from nearby decks and a short, dark tail.
    fn air(&mut self) -> [Buf; 2] { [0.0, 1.0].map(|c| { let mut l = 0.0; let mut y: Buf = (0..rnd_js(1.7 * FS)).map(|i| { let t = i as f64 / FS; let k = 0.55 * (-t * 1.6).exp() + 0.05; l += k * (self.white() - l); (l * (-t * 4.4).exp() * (t / 0.012).min(1.0) * 0.6) as f32 }).collect();
        for (t, g) in [(0.013, 0.5), (0.021, 0.42), (0.034, 0.34), (0.052, 0.25), (0.078, 0.2)] { add(&mut y[rnd_js((t + c * 0.0021) * FS) as usize], g) } let e = y.iter().map(|v| *v as f64 * *v as f64).sum::<f64>().sqrt(); for v in &mut y { *v = (*v as f64 / e) as f32 } y }) }
}
/// Small brass hand bell, two light touches.
fn checkpoint() -> Buf { let mut y = buf(2.2); for (at, f, g) in [(0.002, 1174.7, 0.8), (0.13, 1760.0, 0.9)] { let mut x = buf(2.2); hit(&mut x, at, 0.35, g); ring(&mut y, &x, &[[f * 0.5, 1.1, 0.18], [f, 1.5, 1.0], [f * 1.003, 1.3, 0.5], [f * 1.19, 0.7, 0.16], [f * 2.0, 0.8, 0.4], [f * 2.74, 0.45, 0.25], [f * 3.76, 0.25, 0.14], [f * 5.1, 0.12, 0.08]]) } finish(y, 0.7, 300.0) }
/// Marimba-like timber bars and steel bars: a short rising call and a warm open chord.
fn win() -> Buf {
    let mut y = buf(4.2); let mut bar = |wood: bool, at: f64, f: f64, g: f64| { let mut x = buf(4.2); hit(&mut x, at, if wood { 1.3 } else { 0.45 }, g);
        if wood { ring(&mut y, &x, &[[f, 0.75 * (262.0 / f).powf(0.35), 1.0], [f * 3.93, 0.16, 0.34], [f * 9.6, 0.05, 0.12]]); ring(&mut y, &x, &[[210.0, 0.03, 0.2]]) } else { ring(&mut y, &x, &[[f, 2.6, 0.55], [f * 1.002, 2.4, 0.3], [f * 2.756, 0.9, 0.2], [f * 5.404, 0.35, 0.1]]) } };
    let (g4, c5, e5, g5, c6, c4, c3) = (392.0, 523.25, 659.26, 784.0, 1046.5, 261.63, 130.81);
    for (i, (t, f)) in [(0.0, g4), (0.14, c5), (0.28, e5), (0.42, g5), (0.68, e5), (0.82, g5)].into_iter().enumerate() { bar(true, 0.004 + t, f, 0.75 + i as f64 * 0.05); bar(true, 0.004 + t, f / 2.0, 0.35); bar(false, 0.006 + t, f, 0.3) }
    let t = 1.02; for (d, f, g) in [(0.0, c3, 1.2), (0.008, c4, 1.0), (0.016, g4, 0.7), (0.024, c5, 0.8)] { bar(true, t + d, f, g) } for (d, f, g) in [(0.0, c5, 0.7), (0.03, e5, 0.6), (0.06, g5, 0.6), (0.09, c6, 0.75)] { bar(false, t + d, f, g) }
    for (i, f) in [c6, e5 * 2.0, g5 * 2.0].into_iter().enumerate() { bar(false, t + 0.3 + i as f64 * 0.09, f, 0.22) } finish(y, 0.86, 700.0)
}
fn click() -> Buf { let (mut x, mut y) = (buf(0.09), buf(0.09)); hit(&mut x, 0.001, 0.9, 1.0); ring(&mut y, &x, &[[620.0, 0.03, 1.0], [1480.0, 0.018, 0.7], [2700.0, 0.01, 0.4]]); finish(y, 0.5, 12.0) }

pub struct Bank { pub gap: Vec<Buf>, pub rivet: Vec<Buf>, pub squeak: Vec<Buf>, pub claws: Vec<Buf>, pub creak: Vec<Buf>, pub land_wood: Buf, pub land_metal: Buf, pub hop_wood: Buf, pub hop_metal: Buf, pub bird: Buf, pub whoosh: Buf, pub fall: Buf, pub checkpoint: Buf, pub win: Buf, pub click: Buf, pub crash_wood: Buf, pub crash_metal: Buf,
    /// Looping roughness, played faster as the wheel rolls faster, then rung through the deck's impulse response.
    pub roll_wood: Buf, pub roll_metal: Buf, pub ir_wood: Buf, pub ir_metal: Buf, pub wind: [Buf; 2], pub air: [Buf; 2] }
impl Bank {
    pub fn synthesise() -> Self {
        let s = &mut Synth { seed: 20260 };
        Bank { gap: (0..6).map(|i| s.gap(i)).collect(), rivet: (0..5).map(|i| s.rivet(i)).collect(), squeak: (0..5).map(|i| s.squeak(i)).collect(), claws: (0..6).map(|i| s.claws(i)).collect(), creak: (0..5).map(|_| s.creak()).collect(),
            land_wood: s.land_wood(), land_metal: s.land_metal(), hop_wood: s.hop_wood(), hop_metal: s.hop_metal(), bird: s.bird(), whoosh: s.whoosh(), fall: s.fall(), checkpoint: checkpoint(), win: win(), click: click(), crash_wood: s.crash(false), crash_metal: s.crash(true), roll_wood: s.excite(false), roll_metal: s.excite(true),
            ir_wood: { let (mut x, mut y) = (buf(0.4), buf(0.4)); x[0] = 1.0; ring(&mut y, &x, &s.wood(124.0, 1.0)); ring(&mut y, &x, &CHEESE.map(|[f, t, g]| [f, t, g * 0.7])); rms_to(finish(y, 1.0, 40.0), 0.02) },
            ir_metal: { let (mut x, mut y) = (buf(1.1), buf(1.1)); x[0] = 1.0; ring(&mut y, &x, &s.plate(0.62, 8200.0, 1.3)); rms_to(finish(y, 1.0, 150.0), 0.02) }, wind: [s.wind(0.0), s.wind(1.0)], air: s.air() }
    }
}
