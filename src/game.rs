//! The game loop: title, riding, wipe-outs, checkpoints and the finish. Ported from js/main.js; knows nothing about windows or drawing.
use crate::{particles::{Kind, Particles}, tumble::Tumble}; use cheese_core::{anim::{self, Animator, Rig}, camera::*, level::*, model::Model, physics::{self, Crash, Event, Ride}}; use cheese_render::{Frame, Tier}; use glam::{DAffine3, DMat3, DQuat, DVec3, Mat4}; use std::sync::Arc;
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Phase { Title, Ride, Fall, Win }
/// A sound to play now.
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Cue { Hop(Mat), Land { gain: f64, mat: Mat }, Crash(Mat), Fall, Squeak(f64), Bounce, Boing, Crack, Squelch(f64), /// loudness: how near it is
    Shot(f64), Snap(f64), Slam(Mat, f64), Creak(f64), Checkpoint, Win, Click }
/// Something the screens need to react to.
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Notice { Wipeout(Crash), Finished { time: f64, best: f64, falls: u32 }, NewBest(f64) }
pub struct Game { pub ride: Ride, pub rig: CameraRig, anim: Animator, tumble: Tumble, particles: Particles, pub phase: Phase, pub time: f64, pub started: bool, pub cp: usize, pub falls: u32, pub best: Option<f64>, wait: f64, win_t: f64, cut: bool, carded: bool, hit_cool: f64, acc: f64, blow: f64, watch: DVec3, wheel: DAffine3, mouse: DAffine3, pub cues: Vec<Cue>, pub notices: Vec<Notice>, /// the test bot, when it is playing
    pub pilot: Option<cheese_core::bot::Pilot>, /// whether knocks may shake the camera
    pub shaking: bool }
impl Game {
    pub fn new(mouse_model: &[u8], level: Arc<Level>, best: Option<f64>) -> Self {
        let mut g = Game { tumble: Tumble::new(&level), ride: Ride::new(level), rig: CameraRig::default(), anim: Animator::new(Rig::new(&Model::parse(mouse_model))), particles: Particles::default(), phase: Phase::Title, time: 0.0, started: false, cp: 0, falls: 0, best, wait: 0.0, win_t: 0.0, cut: false, carded: false, hit_cool: 0.0, acc: 0.0, blow: 0.0, watch: DVec3::ZERO, wheel: DAffine3::IDENTITY, mouse: DAffine3::IDENTITY, cues: vec![], notices: vec![], pilot: None, shaking: true };
        g.pose(); g.rig.snap(&g.ride); g
    }
    /// Moves to another course, waiting at its start.
    pub fn set_level(&mut self, level: Arc<Level>, best: Option<f64>) { self.tumble = Tumble::new(&level); self.ride = Ride::new(level); self.best = best; self.leave() }
    /// Gives up the ride and goes back to the title view.
    pub fn leave(&mut self) { self.restart(); self.phase = Phase::Title; self.rig.cut(TITLE) }
    fn pose(&mut self) {
        let r = &self.ride; let ((sh, ch), (sl, cl)) = (r.heading.sin_cos(), r.lean.sin_cos()); let y = DVec3::new(ch * sl, cl, sh * sl); let q = DQuat::from_mat3(&DMat3::from_cols(DVec3::new(ch * cl, -sl, sh * cl), y, DVec3::new(-sh, 0.0, ch))); let p = DVec3::new(r.x, r.y, r.z);
        self.wheel = DAffine3::from_rotation_translation(q * DQuat::from_rotation_x(-r.roll), p + y * WHEEL_R); self.mouse = DAffine3::from_rotation_translation(q, p + y * WHEEL_R * 2.0);
    }
    /// Back to the last checkpoint.
    pub fn respawn(&mut self) { self.tumble.stop(); self.ride.reset(self.ride.level.checkpoints[self.cp]); self.phase = Phase::Ride; self.pose(); self.rig.snap(&self.ride); self.rig.s.az = 0.0; self.rig.shot(CHASE, 5.0) }
    pub fn play(&mut self) { self.cues.push(Cue::Click); self.phase = Phase::Ride; self.started = false; self.time = 0.0; self.falls = 0; self.rig.shot(CHASE, 2.4) }
    pub fn restart(&mut self) { self.cp = 0; self.time = 0.0; self.falls = 0; self.started = false; self.respawn() }
    fn at_wheel(&self, up: f64) -> DVec3 { DVec3::new(self.ride.x, self.ride.y + up, self.ride.z) }
    fn drift(&self, k: f64, y: f64) -> DVec3 { DVec3::new(self.ride.wx * k, y, self.ride.wz * k) }
    fn handle(&mut self, e: Event) { match e {
        Event::Crash(c) => { self.falls += 1; self.phase = Phase::Fall; self.wait = if c == Crash::Fall { 0.75 } else { 0.95 }; // long enough to laugh, too short to sulk
            self.tumble.start(&self.ride, self.wheel, self.mouse); self.rig.shake = 1.0; self.notices.push(Notice::Wipeout(c)); self.cues.push(if c == Crash::Fall { Cue::Fall } else { Cue::Crash(self.ride.surface) }); self.cues.push(Cue::Squeak(0.8)); self.particles.burst(self.at_wheel(0.1), self.drift(0.4, 1.5), Kind::Crumbs) }
        Event::Hop(m) => self.cues.push(Cue::Hop(m)),
        Event::Land { impact, mat } => { let k = (impact / 7.0).min(1.0); self.cues.push(Cue::Land { gain: 0.3 + k, mat }); self.rig.shake = self.rig.shake.max(k * 0.5); if k > 0.35 { self.particles.burst(self.at_wheel(0.03), self.drift(0.3, 0.7), if mat == Mat::Metal { Kind::Sparks } else { Kind::Dust }) } }
        Event::Bounce => { self.cues.push(Cue::Bounce); self.particles.burst(self.at_wheel(0.03), self.drift(0.2, 0.9), Kind::Dust) }
        Event::Crack => { self.cues.push(Cue::Crack); self.particles.burst(self.at_wheel(0.02), self.drift(0.2, 0.3), Kind::Dust) }
        Event::Squelch => { self.cues.push(Cue::Squelch(1.0)); self.particles.burst(self.at_wheel(0.02), self.drift(0.2, 0.6), Kind::Crumbs) }
        Event::Boing => { self.cues.push(Cue::Boing); self.rig.shake = self.rig.shake.max(0.5); self.particles.burst(self.at_wheel(0.3), self.drift(0.3, 0.8), Kind::Sparks) }
        Event::Click => self.cues.push(Cue::Click),
        Event::Bump => self.cues.push(Cue::Land { gain: 0.5, mat: self.ride.surface }),
        Event::Win => { self.phase = Phase::Win; self.win_t = 0.0; self.cut = false; self.cues.push(Cue::Win); if self.best.is_none_or(|b| self.time < b) { self.best = Some(self.time); self.notices.push(Notice::NewBest(self.time)) } }
    } }
    fn tick(&mut self, dt: f64, mut i: physics::Input) {
        if let Some(p) = &mut self.pilot { i = p.input(&self.ride) }
        if i.throttle != 0.0 || i.jump || i.lean != 0.0 { self.started = true } if self.started { self.time += dt }
        self.ride.step(dt, if self.started { i } else { physics::Input::default() }); if !self.started { self.ride.lean *= 0.96; self.ride.lean_rate *= 0.96 }
        for e in std::mem::take(&mut self.ride.events) { self.handle(e) }
        for (i, c) in self.ride.level.checkpoints.iter().enumerate() { if i > self.cp && self.ride.grounded && (self.ride.x - c.x).hypot(self.ride.z - c.z) < 2.1 { self.cp = i; self.cues.push(Cue::Checkpoint) } }
    }
    /// Strength of the wind on the wheel, 0 to 1.
    pub fn wind(&self) -> f64 { let r = &self.ride; r.level.fans.iter().map(|f| { let [x, z] = f.push(r.x, r.z, r.t); x.hypot(z) / f.force }).fold(0.0, f64::max) }
    /// Dust streaming from every fan near enough to see, so that gusts show before they are felt.
    fn gusts(&mut self, dt: f64) {
        self.blow += dt; if self.blow < 0.045 { return } self.blow = 0.0; let level = self.ride.level.clone(); let t = self.ride.t;
        for f in level.fans.iter().filter(|f| (f.x - self.ride.x).hypot(f.z - self.ride.z) < 22.0 && f.gust(t) > 0.25) {
            let k = |n: f64| { let x = (t * n).sin() * 43758.5; x - x.floor() }; let (s, c) = f.heading.sin_cos(); let (across, up) = ((k(91.7) - 0.5) * 1.7, 0.45 + k(57.3) * 1.4); let from = DVec3::new(f.x - s * (f.back - 0.3) + c * across, f.top + up, f.z + c * (f.back - 0.3) + s * across); self.particles.wisp(from, DVec3::new(s, 0.0, -c) * 13.0 * f.gust(t));
        }
    }
    /// Guns going off, cheese landing and blocks about to flip, as far as they can be seen.
    fn theatre(&mut self, dt: f64) {
        let level = self.ride.level.clone(); let t = self.ride.t; let near = |x: f64, z: f64| { let d = (x - self.ride.x).hypot(z - self.ride.z); (d < 24.0).then(|| (1.0 / (1.0 + d * 0.16)).powi(2)) }; let mut bursts = vec![]; let mut cues = vec![];
        for q in &level.cannons { let Some(g) = near(q.x, q.z) else { continue }; let (s, c) = q.heading.sin_cos(); let (age, land) = (q.age(t), q.reach / q.speed);
            if age < dt { cues.push(Cue::Shot(g)); bursts.push((DVec3::new(q.x + s * 0.2, q.top + MUZZLE, q.z - c * 0.2), DVec3::new(s * 3.0, 0.5, -c * 3.0), Kind::Dust)) }
            if age >= land && age - dt < land { cues.push(Cue::Squelch(g)); bursts.push((DVec3::new(q.x + s * q.reach, q.top + 0.05, q.z - c * q.reach), DVec3::new(s, 1.4, -c), Kind::Crumbs)) } }
        for q in &level.rollers { let (s, c) = q.heading.sin_cos(); let [a, side, up] = q.muzzle; let at = DVec3::new(q.x + s * a + c * side, q.top + up, q.z - c * a + s * side); if let Some(g) = near(at.x, at.z) && q.shot(t, 0).0 < dt { cues.push(Cue::Shot(g)); bursts.push((at, DVec3::new(s * 4.0, 0.6, -c * 4.0), Kind::Dust)) }
            for k in 0..VOLLEY { if q.ball(&level, t, k).is_none() && let Some((p, _)) = q.ball(&level, t - dt, k) && let Some(g) = near(p[0], p[2]) { cues.push(Cue::Squelch(g)); bursts.push((DVec3::from(p), DVec3::new(s, 2.0, -c), Kind::Crumbs)) } } }
        for (q, at) in level.traps.iter().zip(&self.ride.sprung) { let age = t - at; if age >= TRAP_WAIT && age - dt < TRAP_WAIT && let Some(g) = near(q.x, q.z) { cues.push(Cue::Snap(g)); bursts.push((DVec3::new(q.x, q.top + 0.1, q.z), DVec3::Y, Kind::Dust)) } }
        for q in &level.presses { let age = q.age(t); if age >= PRESS_FALL && age - dt < PRESS_FALL && let Some(g) = near(q.x, q.z) { cues.push(Cue::Slam(if q.side == 0.0 { Mat::Metal } else { Mat::Wood }, g)); bursts.push((DVec3::new(q.x, q.top + 0.1, q.z), DVec3::Y * 1.2, Kind::Dust)) } }
        for s in &level.surfaces { if let (Motion::Flip { period, .. }, Some(age)) = (s.motion, s.flip_age(t)) && let Some(g) = near(s.x, s.z) { let warn = period - FLIP_WARN; if age >= warn && age - dt < warn { cues.push(Cue::Creak(g)) } } }
        self.cues.extend(cues); for (p, v, k) in bursts { self.particles.burst(p, v, k) }
    }
    /// Advances one displayed frame. True when a physics step has used up the jump.
    pub fn update(&mut self, dt: f64, mut input: physics::Input, aspect: f64) -> bool {
        const H: f64 = 1.0 / 120.0; let mut used = false;
        if self.phase == Phase::Ride { self.acc += dt; while self.acc >= H && self.phase == Phase::Ride { self.tick(H, input); used |= input.jump; input.jump = false; self.acc -= H } if self.phase != Phase::Fall { self.pose() } } else { self.ride.t += dt }
        match self.phase {
            Phase::Title => { self.ride.lean = (self.ride.t * 0.9).sin() * 0.02; self.pose() }
            Phase::Win => { self.win_t += dt; let r = &mut self.ride; r.v *= (-1.6 * dt).exp(); r.lean *= (-4.0 * dt).exp(); r.x += r.heading.sin() * r.v * dt; r.z -= r.heading.cos() * r.v * dt; r.roll += r.v / WHEEL_R * dt; self.pose(); if self.win_t > 0.9 && !self.cut { self.cut = true; self.rig.cut(WIN) }
                if self.win_t > 2.1 && !self.carded { self.carded = true; self.notices.push(Notice::Finished { time: self.time, best: self.best.unwrap_or(self.time), falls: self.falls }) } }
            _ => {}
        } if self.phase != Phase::Win { self.carded = false }
        if self.phase == Phase::Fall {
            self.wait -= dt; self.hit_cool -= dt;
            if let Some(m) = self.tumble.step(dt, &self.ride) { self.wheel = m.wheel; self.mouse = m.mouse; self.watch = m.centre + DVec3::Y * 0.1; if m.hit > 1.6 && self.hit_cool < 0.0 { self.hit_cool = 0.12; self.cues.push(Cue::Land { gain: (m.hit / 6.0).min(1.0), mat: self.ride.surface }) } }
            self.rig.watch(self.watch); if self.wait <= 0.0 { self.respawn() }
        }
        let r = &self.ride; let mode = match self.phase { Phase::Title => anim::Mode::Idle, Phase::Fall => anim::Mode::Fall, Phase::Win => anim::Mode::Win, Phase::Ride if !r.grounded && r.air_t > 0.05 => anim::Mode::Air, Phase::Ride if r.v.abs() < 0.05 && !self.started => anim::Mode::Idle, Phase::Ride => anim::Mode::Ride };
        let state = anim::State { mode, on_wheel: self.phase != Phase::Fall, speed: r.v, lean: r.lean, lean_rate: r.lean_rate, steer: r.steer, vy: r.vy, panic: r.panic(), look_at: matches!(self.phase, Phase::Title | Phase::Win).then_some(self.rig.pos) };
        self.anim.update(dt, &state, self.mouse); self.gusts(dt); self.theatre(dt); self.particles.update(dt); if !self.shaking { self.rig.shake = 0.0 } self.rig.update(dt, &self.ride, aspect); used
    }
    pub fn frame(&self, tier: Tier) -> Frame {
        let rig = &self.rig; let z = (rig.pos - rig.target()).normalize(); let x = rig.up.cross(z).normalize(); let cam = DMat3::from_cols(x, z.cross(x), z); let m = |a: &DAffine3| Mat4::from(a.as_affine3a());
        // the sun's shadow follows the action, moving in whole texels so edges do not crawl
        let r = &self.ride; let sun = DVec3::from(SUN_DIR); let fall = self.phase == Phase::Fall; let mut at = if fall { DVec3::new(self.watch.x, r.last_top, self.watch.z) } else { self.wheel.translation }; if self.phase == Phase::Ride { at += DVec3::new(r.heading.sin(), 0.0, -r.heading.cos()) * tier.shadow_span() * 0.35 }
        let texel = 2.0 * tier.shadow_span() / tier.shadow_size() as f64; let sx = DVec3::new(-sun.z, 0.0, sun.x).normalize(); let sy = sun.cross(sx); let snap = |v: f64| cheese_core::geo::round(v / texel) * texel; let target = sx * snap(at.dot(sx)) + sy * snap(at.dot(sy)) + sun * at.dot(sun);
        let since = |v: &[f64]| v.iter().map(|at| if at.is_finite() { (r.t - at) as f32 } else { -1.0 }).collect(); let l = self.anim.life; let q = DQuat::from_mat3(&cam).as_quat(); let bits = |k| self.particles.instances(k, q);
        Frame { time: r.t as f32, camera: m(&DAffine3 { matrix3: cam, translation: rig.pos }), fov: rig.fov as f32, sun: (target + sun * 32.0).as_vec3(), sun_target: target.as_vec3(), mouse: m(&self.mouse), wheel: m(&self.wheel), bones: self.anim.bones().iter().map(m).collect(), breath: l.breath as f32, blink: l.blink as f32, whisk: l.whisk as f32, whisk_fwd: l.whisk_fwd as f32, drag: l.drag.as_vec3(),
            focus: (rig.pos.distance(self.mouse.translation) - 0.05) as f32, focus_range: (1.2 + (1.0 - rig.s.focus) * 20.0) as f32, bokeh: (rig.s.focus * 2.4) as f32, crumbs: bits(Kind::Crumbs), dust: bits(Kind::Dust), sparks: bits(Kind::Sparks), touched: since(&r.touched), sprung: since(&r.sprung) }
    }
}
