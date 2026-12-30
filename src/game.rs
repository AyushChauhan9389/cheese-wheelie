//! The game loop: title, riding, wipe-outs, checkpoints and the finish. Ported from js/main.js; knows nothing about windows or drawing.
use crate::{particles::{Kind, Particles}, tumble::Tumble}; use cheese_core::{anim::{self, Animator, Feel, Rig}, camera::*, level::*, model::Model, physics::{self, Crash, Event, Ride, ground_at}}; use cheese_render::{Frame, Tier}; use glam::{DAffine3, DMat3, DQuat, DVec3, Mat4}; use std::sync::Arc;
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Phase { Title, Ride, Fall, Win }
/// A sound to play now.
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Cue { Hop(Mat), Land { gain: f64, mat: Mat }, Crash(Mat), Fall, Squeak(f64), Bounce, Boing, Crack, Squelch(f64), /// loudness: how near it is
    Shot(f64), Boost, Thrill, Snap(f64), Slam(Mat, f64), Creak(f64), Checkpoint, Win, Click }
/// Something the screens need to react to.
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Notice { Thrill(physics::Thrill), Wipeout(Crash), Finished { time: f64, best: f64, falls: u32 }, NewBest(f64) }
pub struct Game { pub ride: Ride, pub rig: CameraRig, anim: Animator, tumble: Tumble, particles: Particles, pub phase: Phase, pub time: f64, pub started: bool, pub cp: usize, pub falls: u32, pub best: Option<f64>, wait: f64, win_t: f64, cut: bool, carded: bool, hit_cool: f64, acc: f64, blow: f64, last_v: f64, watch: DVec3, wheel: DAffine3, mouse: DAffine3, pub cues: Vec<Cue>, pub notices: Vec<Notice>, /// the test bot, when it is playing
    pub pilot: Option<cheese_core::bot::Pilot>, /// whether knocks may shake the camera
    pub shaking: bool }
impl Game {
    pub fn new(mouse_model: &[u8], level: Arc<Level>, best: Option<f64>) -> Self {
        let mut g = Game { tumble: Tumble::new(&level), ride: Ride::new(level), rig: CameraRig::default(), anim: Animator::new(Rig::new(&Model::parse(mouse_model))), particles: Particles::default(), phase: Phase::Title, time: 0.0, started: false, cp: 0, falls: 0, best, wait: 0.0, win_t: 0.0, cut: false, carded: false, hit_cool: 0.0, acc: 0.0, blow: 0.0, last_v: 0.0, watch: DVec3::ZERO, wheel: DAffine3::IDENTITY, mouse: DAffine3::IDENTITY, cues: vec![], notices: vec![], pilot: None, shaking: true };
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
    pub fn respawn(&mut self) { self.tumble.stop(); self.anim.settle(); self.ride.reset(self.ride.level.checkpoints[self.cp]); self.phase = Phase::Ride; self.pose(); self.rig.snap(&self.ride); self.rig.s.az = 0.0; self.rig.shot(CHASE, 5.0) }
    pub fn play(&mut self) { self.cues.push(Cue::Click); self.phase = Phase::Ride; self.started = false; self.time = 0.0; self.falls = 0; self.rig.shot(CHASE, 2.4) }
    pub fn restart(&mut self) { self.cp = 0; self.time = 0.0; self.falls = 0; self.started = false; self.respawn(); self.ride.boost = physics::BOOST_START }
    fn at_wheel(&self, up: f64) -> DVec3 { DVec3::new(self.ride.x, self.ride.y + up, self.ride.z) }
    fn drift(&self, k: f64, y: f64) -> DVec3 { DVec3::new(self.ride.wx * k, y, self.ride.wz * k) }
    fn handle(&mut self, e: Event) { match e {
        Event::Crash(c) => { self.falls += 1; self.phase = Phase::Fall; self.wait = if c == Crash::Fall { 0.75 } else { 0.95 }; // long enough to laugh, too short to sulk
            self.tumble.start(&self.ride, self.wheel, self.mouse); match c { Crash::Fall => {} Crash::Topple => self.anim.feel(Feel::Topple(physics::sign(self.ride.lean))), _ => self.anim.feel(Feel::Hit) } self.rig.shake = 1.0; self.notices.push(Notice::Wipeout(c)); self.cues.push(if c == Crash::Fall { Cue::Fall } else { Cue::Crash(self.ride.surface) }); self.cues.push(Cue::Squeak(0.8)); self.particles.burst(self.at_wheel(0.1), self.drift(0.4, 1.5), Kind::Crumbs) }
        Event::Hop(m) => { self.anim.feel(Feel::Jump(self.ride.vy)); self.cues.push(Cue::Hop(m)) }
        Event::Land { impact, mat } => { self.anim.feel(Feel::Land(impact)); let k = (impact / 7.0).min(1.0); self.cues.push(Cue::Land { gain: 0.3 + k, mat }); self.rig.shake = self.rig.shake.max(k * 0.5); if k > 0.35 { self.particles.burst(self.at_wheel(0.03), self.drift(0.3, 0.7), if mat == Mat::Metal { Kind::Sparks } else { Kind::Dust }) } }
        Event::Bounce => { self.anim.feel(Feel::Jump(self.ride.vy)); self.cues.push(Cue::Bounce); self.particles.burst(self.at_wheel(0.03), self.drift(0.2, 0.9), Kind::Dust) }
        Event::Crack => { self.cues.push(Cue::Crack); self.particles.burst(self.at_wheel(0.02), self.drift(0.2, 0.3), Kind::Dust) }
        Event::Squelch => { self.cues.push(Cue::Squelch(1.0)); self.particles.burst(self.at_wheel(0.02), self.drift(0.2, 0.6), Kind::Crumbs) }
        Event::Boing => { self.cues.push(Cue::Boing); self.rig.shake = self.rig.shake.max(0.5); self.particles.burst(self.at_wheel(0.3), self.drift(0.3, 0.8), Kind::Sparks) }
        Event::Click => self.cues.push(Cue::Click), Event::Boost => { self.cues.push(Cue::Boost); self.rig.shake = self.rig.shake.max(0.25) } Event::Thrill(k) => { if k == physics::Thrill::Save { self.anim.feel(Feel::Save) } self.cues.push(Cue::Thrill); self.notices.push(Notice::Thrill(k)) }
        Event::Bump => self.cues.push(Cue::Land { gain: 0.5, mat: self.ride.surface }),
        Event::Win => { self.anim.feel(Feel::Cheer); self.phase = Phase::Win; self.win_t = 0.0; self.cut = false; self.cues.push(Cue::Win); if self.best.is_none_or(|b| self.time < b) { self.best = Some(self.time); self.notices.push(Notice::NewBest(self.time)) } }
    } }
    fn tick(&mut self, dt: f64, mut i: physics::Input) {
        if let Some(p) = &mut self.pilot { i = p.input(&self.ride) }
        if i.throttle != 0.0 || i.jump || i.lean != 0.0 { self.started = true } if self.started { self.time += dt }
        self.ride.step(dt, if self.started { i } else { physics::Input::default() }); if !self.started { self.ride.lean *= 0.96; self.ride.lean_rate *= 0.96 }
        for e in std::mem::take(&mut self.ride.events) { self.handle(e) }
        for (i, c) in self.ride.level.checkpoints.iter().enumerate() { if i > self.cp && self.ride.grounded && (self.ride.x - c.x).hypot(self.ride.z - c.z) < 2.1 { self.cp = i; self.cues.push(Cue::Checkpoint) } }
    }
    /// How near the landing is, 0 to 1, and whether there is nothing below to land on. Only the mouse's pose depends on it.
    fn below(&self) -> (f64, f64) {
        let r = &self.ride; if r.grounded { return (0.0, 0.0) } let y = |s: f64| r.y + r.vy * s - 7.5 * s * s; // follows the flight until it meets a deck
        let deck = (1..=40).map(|i| i as f64 * 0.04).take_while(|s| y(*s) > r.last_top - 1.7).find_map(|s| ground_at(&r.level, r.x + r.wx * s, r.z + r.wz * s, y(s - 0.04) + 0.1, false, r.t, &r.touched).filter(|g| y(s) <= g.y));
        deck.map_or((0.0, (r.vy < 1.0) as u8 as f64), |g| (((0.16 - (r.vy + (r.vy * r.vy + 30.0 * (r.y - g.y)).max(0.0).sqrt()) / 15.0) / 0.12).clamp(0.0, 1.0), 0.0))
    }
    /// The nearest danger ahead, for the mouse to glance at.
    fn danger(&self) -> Option<DVec3> {
        let r = &self.ride; let l = &r.level; let t = r.t; let (s, c) = r.heading.sin_cos();
        let swings = l.pendulums.iter().map(|q| { let a = q.angle(t); let k = q.length * a.sin(); DVec3::new(q.x + q.heading.cos() * k, q.pivot_y - q.length * a.cos(), q.z + q.heading.sin() * k) }); let beams = l.sweepers.iter().map(|q| { let (s, c) = q.angle(t).sin_cos(); let k = q.length * 0.7; DVec3::new(q.x + c * k, q.top + SWEEP_H, q.z + s * k) });
        let stones = l.stones.iter().map(|q| { let [x, z] = q.at(t); DVec3::new(x, q.top, z) }); let slams = l.presses.iter().map(|q| DVec3::new(q.x, q.top + q.gap(t), q.z)); let goo = l.cannons.iter().filter_map(|q| q.blob(t).map(DVec3::from)); let balls = l.rollers.iter().flat_map(|q| (0..VOLLEY).filter_map(move |k| q.ball(l, t, k).map(|b| DVec3::from(b.0))));
        let far = |p: &DVec3| (p.x - r.x).hypot(p.z - r.z); swings.chain(beams).chain(stones).chain(slams).chain(goo).chain(balls).filter(|p| far(p) < 6.0 && (p.x - r.x) * s - (p.z - r.z) * c > 0.0).min_by(|a, b| far(a).total_cmp(&far(b)))
    }
    /// Strength of the wind on the wheel, 0 to 1.
    pub fn wind(&self) -> f64 { let r = &self.ride; r.level.fans.iter().map(|f| { let [x, z] = f.push(r.x, r.z, r.t); x.hypot(z) / f.force }).fold(0.0, f64::max) }
    /// Dust streaming from every fan near enough to see, so that gusts show before they are felt.
    fn gusts(&mut self, dt: f64) {
        self.blow += dt; if self.blow < 0.045 { return } self.blow = 0.0; if self.ride.boosting && self.phase == Phase::Ride { let r = &self.ride; let (s, c) = r.heading.sin_cos(); let k = |n: f64| { let x = (r.t * n).sin() * 43758.5; x - x.floor() - 0.5 }; for q in [71.3, 37.9] { self.particles.wisp(DVec3::new(r.x - s * 0.45 + c * k(q) * 0.3, r.y + 0.08 + 0.2 * k(q * 1.7).abs(), r.z + c * 0.45 + s * k(q) * 0.3), DVec3::new(-s * 2.5, 0.9, c * 2.5)) } } let level = self.ride.level.clone(); let t = self.ride.t;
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
        let riding = self.phase == Phase::Ride; let (reach, void) = if riding { self.below() } else { (0.0, (self.phase == Phase::Fall && self.ride.crash == Some(Crash::Fall)) as u8 as f64) };
        let look_at = match self.phase { Phase::Title | Phase::Win => Some(self.rig.pos), Phase::Ride if !self.started => (self.ride.t % 6.0 > 4.4).then_some(self.rig.pos), Phase::Ride => self.danger(), Phase::Fall => None }; // looks back at the player now and then while it waits
        let r = &self.ride; let pull = if riding && r.grounded && dt > 0.0 { (r.v - self.last_v) / dt } else { 0.0 }; let mode = match self.phase { Phase::Title => anim::Mode::Idle, Phase::Fall => anim::Mode::Fall, Phase::Win => anim::Mode::Win, Phase::Ride if !r.grounded && r.air_t > 0.05 => anim::Mode::Air, Phase::Ride if r.v.abs() < 0.05 && !self.started => anim::Mode::Idle, Phase::Ride => anim::Mode::Ride };
        let state = anim::State { mode, on_wheel: self.phase != Phase::Fall, speed: r.v, lean: r.lean, lean_rate: r.lean_rate, steer: r.steer, vy: r.vy, panic: r.panic(), duck: (r.boosting && self.phase == Phase::Ride) as u8 as f64, look_at, pull, rush: if riding { ((r.v.abs() - 4.0) / 2.0).clamp(0.0, 1.0) } else { 0.0 }, tip: if riding && r.grounded { r.panic() * physics::sign(r.lean + r.lean_rate * 0.18) } else { 0.0 }, reach, void }; self.last_v = r.v;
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

#[cfg(test)] mod tests { use super::*; use cheese_core::stock::{self, STOCK}; use physics::Input;
    /// A ride: the map, how it starts, what is done at each moment (seconds, and how long a frame is), and how it has to end.
    struct Move { name: &'static str, map: &'static str, secs: f64, from: f64, every: usize, v: f64, spot: fn(&Level) -> Spot, act: fn(f64, f64, &mut Game) -> Input, ends: Option<Crash> }
    const RIDE: Move = Move { name: "", map: "", secs: 1.7, from: 0.4, every: 3, v: 3.0, spot: |_| Spot { x: 0.0, y: 0.0, z: 1.0, heading: 0.0 }, act: |_, _, g| keep(g, 3.0), ends: None };
    fn once(t: f64, dt: f64, at: f64) -> bool { t >= at && t - dt < at }
    /// A place some way before something on the course.
    fn before(l: &Level, x: f64, z: f64, heading: f64, by: f64) -> Spot { let (s, c) = heading.sin_cos(); let (x, z) = (x - s * by, z + c * by); Spot { x, y: ground_at(l, x, z, 1e9, false, 0.0, &[]).expect("a deck").y, z, heading } }
    /// Rolls on slowly and stops after this far.
    fn stop(g: &Game, from: Spot, by: f64) -> Input { let r = &g.ride; keep(g, ((by - (r.x - from.x).hypot(r.z - from.z)) * 3.0).clamp(0.0, 2.0)) }
    fn keep(g: &Game, v: f64) -> Input { Input { throttle: ((v - g.ride.v) * 3.0).clamp(-1.0, 1.0), lean: (-g.ride.lean * 6.0 - g.ride.lean_rate).clamp(-1.0, 1.0), ..Default::default() } }
    /// Throws the wheel up like a spring pad.
    fn toss(g: &mut Game, vy: f64) { let r = &mut g.ride; r.vy = vy; r.y += 0.04; r.grounded = false; r.air_t = 0.1; r.events.push(Event::Bounce) }
    /// Tips the wheel nearly over to one side and back.
    fn tip(g: &mut Game, t: f64, side: f64) -> Input { let lean = |t: f64| side * 0.80 * (t * 1.15).sin().max(0.0).powi(2) * (1.0 + 0.06 * (t * 9.0).sin()); if t < 2.8 { g.ride.lean = lean(t); g.ride.lean_rate = (lean(t + 0.01) - lean(t)) * 100.0; } g.ride.heading = 0.0; Input { throttle: 0.5, ..Default::default() } }
    fn topple(g: &mut Game, t: f64, side: f64) -> Input { if t < 0.35 { keep(g, 2.0) } else { Input { lean: side, ..Default::default() } } }
    const LOG: fn(&Level) -> Spot = |l| { let q = &l.pendulums[0]; before(l, q.x, q.z, q.heading, 1.5) };
    const TRAP: fn(&Level) -> Spot = |l| { let q = &l.traps[0]; before(l, q.x, q.z, q.heading, 1.6) };
    const STONE: fn(&Level) -> Spot = |l| { let q = &l.stones[0]; before(l, q.x, q.z, q.heading, 0.0) };
    const MOVES: [Move; 15] = [
        Move { name: "ride", ..RIDE },
        Move { name: "hop", secs: 1.6, from: 0.36, act: |t, dt, g| Input { jump: once(t, dt, 0.4), ..keep(g, 3.0) }, ..RIDE },
        Move { name: "pad", secs: 2.4, from: 0.36, every: 5, act: |t, dt, g| { if once(t, dt, 0.4) { toss(g, 9.5) } keep(g, 3.0) }, ..RIDE },
        Move { name: "speed", secs: 3.6, every: 8, v: 0.0, act: |t, _, g| { if t > 1.4 && t < 2.3 { g.ride.v = g.ride.v.max(6.0) } Input { throttle: if t < 0.5 { 0.0 } else if t < 2.3 { 1.0 } else { -1.0 }, lean: keep(g, 0.0).lean + 1e-9, ..Default::default() } }, ..RIDE },
        Move { name: "boost", secs: 2.4, every: 5, act: |t, _, g| { if t < 0.1 { g.ride.boost = 1.0 } g.ride.heading = 0.0; Input { boost: t > 0.5 && t < 1.5, ..keep(g, 3.0) } }, ..RIDE },
        Move { name: "tip-right", secs: 3.9, from: 0.6, every: 8, v: 2.0, act: |t, _, g| tip(g, t, 1.0), ..RIDE },
        Move { name: "tip-left", secs: 3.9, from: 2.2, every: 3, v: 2.0, act: |t, _, g| tip(g, t, -1.0), ..RIDE },
        Move { name: "edge", secs: 1.9, v: 4.0, spot: |_| Spot { x: 1.6, y: 0.15, z: -14.0, heading: 1.5708 }, act: |_, _, g| keep(g, 4.0), ends: Some(Crash::Fall), ..RIDE },
        Move { name: "topple-right", v: 2.0, act: |t, _, g| topple(g, t, 1.0), ends: Some(Crash::Topple), ..RIDE },
        Move { name: "topple-left", v: 2.0, act: |t, _, g| topple(g, t, -1.0), ends: Some(Crash::Topple), ..RIDE },
        Move { name: "log", secs: 3.0, from: 0.2, every: 7, v: 1.0, spot: LOG, act: |_, _, g| stop(g, LOG(&g.ride.level), 1.5), ends: Some(Crash::Log), ..RIDE },
        Move { name: "trap", map: "Limburger", secs: 2.4, from: 0.2, every: 5, v: 1.0, spot: TRAP, act: |_, _, g| stop(g, TRAP(&g.ride.level), 1.6), ends: Some(Crash::Trap), ..RIDE },
        Move { name: "stone", map: "Burrata", secs: 2.6, from: 0.1, every: 7, v: 0.0, spot: STONE, act: |_, _, g| keep(g, 0.0), ends: Some(Crash::Stone), ..RIDE },
        Move { name: "idle", secs: 9.0, every: 20, v: 0.0, act: |_, _, _| Input::default(), ..RIDE },
        Move { name: "win", secs: 4.0, from: 0.3, every: 9, act: |t, dt, g| { if once(t, dt, 0.4) { g.ride.done = true; g.ride.events.push(Event::Win) } keep(g, 3.0) }, ..RIDE } ];
    /// Plays every move. With CHEESE_MOVES=<folder> it also saves the moments for `render/examples/shots.rs`, from the side and from the game's own camera.
    #[test] fn the_mouse_moves_smoothly() {
        let model = std::fs::read("assets/mouse/mouse.gltf.json").unwrap(); let rig = Rig::new(&Model::parse(&model)); let out = std::env::var_os("CHEESE_MOVES").map(std::path::PathBuf::from);
        // a hard landing lets the head go on down as fast as the wheel was falling, 9.5 a second; running paws and knees do up to 14, at any frame rate
        let mut rough = vec![]; let (mut spent, mut frames) = (0.0, 0); for (m, fps) in MOVES.iter().flat_map(|m| [30.0, 60.0, 144.0].map(|f| (m, f))) {
            let code = STOCK.iter().find(|s| s.name == m.map).and_then(|s| s.code.as_ref()); let level = stock::level(code); let spot = (m.spot)(&level); let dt = 1.0 / fps; let mut ended = None;
            let mut g = Game::new(&model, level, None); let (mut old, mut worst): (Option<Vec<DVec3>>, _) = (None, [(0.0, 0, 0.0); 2]); let (mut inside, mut deepest) = (0f64, ("", 0.0)); g.play(); g.ride.reset(spot); g.rig = CameraRig::default(); g.pose(); g.rig.cut(CHASE); g.rig.s = CHASE; g.rig.snap(&g.ride); g.started = m.v != 0.0; g.ride.v = m.v;
            for i in 0..(m.secs * fps) as usize { let t = i as f64 * dt;
                let was = g.phase; let input = (m.act)(t, dt, &mut g); let begun = std::time::Instant::now(); g.update(dt, input, 16.0 / 9.0); ended = ended.or(g.ride.crash); spent += begun.elapsed().as_secs_f64(); frames += 1;
                let points = |off: f64| g.anim.bones().iter().zip(&rig.rest).map(|(b, p)| b.transform_point3(*p + DVec3::splat(off))).collect::<Vec<_>>(); let at = points(0.04); // beside the joints, so that turning counts too
                assert!(at.iter().all(|p| p.is_finite()), "{} at {t:.2}", m.name);
                if let Some(old) = &old && (was != Phase::Fall || g.phase == was) { for (j, (a, b)) in at.iter().zip(old).enumerate().filter(|(j, _)| !rig.names[*j].starts_with("tail")) { let w = &mut worst[["shin", "foot", "toes"].iter().any(|n| rig.names[j].starts_with(n)) as usize]; let d = a.distance(*b) * fps; if d > w.0 { *w = (d, j, t) } } }
                if g.phase != Phase::Fall { for (j, p) in points(0.0).iter().enumerate().filter(|(_, p)| p.x.abs() < WHEEL_HW - 0.01) { let deep = WHEEL_R - (p.y + WHEEL_R).hypot(p.z); if deep > inside { inside = deep; deepest = (rig.names[j].as_str(), t) } } } old = Some(at);
                if let Some(dir) = out.as_ref().filter(|_| fps == 60.0 && t >= m.from && (i - (m.from * 60.0).ceil() as usize).is_multiple_of(m.every)) { save(&g, m, spot, i, dir) } }
            println!("{:13} at {fps:3} body {:4.1} a second ({} at {:.2}), legs {:4.1} ({} at {:.2}), {inside:.3} into the wheel {deepest:.2?}, {ended:?}", m.name, worst[0].0, rig.names[worst[0].1], worst[0].2, worst[1].0, rig.names[worst[1].1], worst[1].2); if worst[0].0 > 12.0 || worst[1].0 > 15.0 || inside > 0.02 { rough.push((m.name, fps)) } assert_eq!(ended, m.ends, "{}", m.name);
        } println!("{:.0} microseconds a frame", spent * 1e6 / frames as f64); assert!(rough.is_empty(), "not smooth: {rough:?}");
    }
    #[test] fn boost_alone_does_not_start_the_clock() { let mut g = Game::new(&std::fs::read("assets/mouse/mouse.gltf.json").unwrap(), CLASSIC.clone(), None); g.play(); for _ in 0..30 { g.update(1.0 / 60.0, Input { boost: true, ..Default::default() }, 1.6); } assert_eq!((g.started, g.time), (false, 0.0)); g.update(1.0 / 60.0, Input { throttle: 1.0, ..Default::default() }, 1.6); assert!(g.started) }
    fn save(g: &Game, m: &Move, spot: Spot, i: usize, dir: &std::path::Path) {
        let f = g.frame(Tier::High); let n = |v: &[f32]| v.to_vec(); let at = if g.phase == Phase::Fall { g.watch } else { g.mouse.translation + DVec3::Y * 0.12 }; let (s, c) = spot.heading.sin_cos(); let eye = at + DVec3::new(c, 0.0, s) * 3.4 + DVec3::new(s, 0.0, -c) * 0.9 + DVec3::Y * 0.25;
        let side = Mat4::from(glam::DAffine3::from_translation(eye).as_affine3a()) * { let z = (eye - at).normalize(); let x = DVec3::Y.cross(z).normalize(); Mat4::from_mat3(DMat3::from_cols(x, z.cross(x), z).as_mat3()) };
        for (view, cam, fov) in [("side", side, 34.0), ("chase", f.camera, f.fov)] { let v = serde_json::json!({ "t": f.time, "world": n(&cam.to_cols_array()), "fov": fov, "sun": n(&f.sun.to_array()), "target": n(&f.sun_target.to_array()), "mouse": n(&f.mouse.to_cols_array()), "wheel": n(&f.wheel.to_cols_array()), "bones": f.bones.iter().map(|b| b.to_cols_array().to_vec()).collect::<Vec<_>>(), "breath": f.breath, "blink": f.blink, "whisk": f.whisk, "whiskFwd": f.whisk_fwd, "drag": n(&f.drag.to_array()), "map": m.map, "touched": f.touched, "sprung": f.sprung, "focus": 3.0, "range": 21.0, "bokeh": 0.0 });
            let dir = dir.join(format!("{}-{view}", m.name)); std::fs::create_dir_all(&dir).unwrap(); std::fs::write(dir.join(format!("{i:04}.json")), v.to_string()).unwrap() }
    }
}
