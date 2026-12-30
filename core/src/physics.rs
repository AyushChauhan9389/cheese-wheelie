//! Ride physics, ported line for line from js/physics.js. No rendering, so it can be tested headlessly.
//! A rolling disc with a rider on top is an inverted pendulum sideways; leaning makes it turn.
use crate::level::*;
use std::{f64::consts::PI, sync::Arc};

const G: f64 = 15.0; const H: f64 = 0.95; const V0: f64 = 2.1; const TURN_GAIN: f64 = 1.15;
const ASSIST: f64 = 0.52; const SELF_RIGHT: f64 = 14.0; const CONTROL: f64 = 11.0;
const DAMP: f64 = 4.2; const AIR_CONTROL: f64 = 4.5; const AIR_DAMP: f64 = 1.5;
const ACCEL: f64 = 5.2; const BRAKE: f64 = 7.5; const DRAG: f64 = 0.42; const VMAX: f64 = 6.6; const VREV: f64 = -1.6;
const HOP: f64 = 5.6; const COYOTE: f64 = 0.1; const BUFFER: f64 = 0.13;
pub const LIMIT: f64 = 0.86; const STEP: f64 = 0.17; const WOBBLE: f64 = 0.35;
const R: f64 = WHEEL_R; const W: f64 = WHEEL_HW;

/// Like Math.sign: zero stays zero, unlike f64::signum.
pub fn sign(x: f64) -> f64 { if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { 0.0 } }

#[derive(Clone, Copy, Debug)]
pub struct Ground { pub y: f64, pub id: u32, pub mat: Mat, pub thick: f64, pub omega: f64, pub cx: f64, pub cz: f64, /// speed of a belt or sliding deck
    pub slide: [f64; 2] }
impl Ground { /// The speed of the ground itself at a point on it.
    fn speed(&self, x: f64, z: f64) -> (f64, f64) { (self.omega * (z - self.cz) + self.slide[0], -self.omega * (x - self.cx) + self.slide[1]) } }

/// Height of the course under a point, ignoring anything higher than `below`. None in open air.
/// `solid`: also meet posts, barrels and blocks, which are walls however tall they are. `touched`: when each deck was first ridden on; a missing entry means never.
pub fn ground_at(level: &Level, x: f64, z: f64, below: f64, solid: bool, t: f64, touched: &[f64]) -> Option<Ground> {
    let mut best: Option<Ground> = None;
    let mut put = |g: Ground, limit: f64| if g.y <= limit && best.is_none_or(|b| g.y > b.y) { best = Some(g) };
    let mut id = 0;
    for s in &level.surfaces {
        id += 1;
        if let Motion::Crumble { hold } = s.motion && touched.get(id as usize - 1).is_some_and(|at| t > at + hold) { continue }
        if s.flip_age(t).is_some_and(|a| a < FLIP_TURN) { continue } let on = t - touched.get(id as usize - 1).copied().unwrap_or(f64::INFINITY);
        let o = s.offset(t); let (dx, dz) = (x - s.x - o[0], z - s.z - o[1]);
        let reach = match s.kind { Kind::Arc { radius, .. } => radius + s.width, Kind::Box { length, .. } | Kind::Ramp { length, .. } => (length + s.width) / 2.0 + 0.1 }; if dx.abs() > reach || dz.abs() > reach { continue } // far away: most decks, most of the time
        let y = match s.kind {
            Kind::Arc { radius, h0, turn, top, rise } => {
                let r = dx.hypot(dz); if (r - radius).abs() > s.width / 2.0 { continue }
                let sg = sign(turn); let (rx, rz) = (-h0.cos() * sg, -h0.sin() * sg);
                let a = (rx * dz - rz * dx).atan2(rx * dx + rz * dz) * sg;
                if a < -0.02 || a > turn.abs() + 0.02 { continue }
                if rise == 0.0 { top } else { top + rise * (a / turn.abs()).clamp(0.0, 1.0) }
            }
            Kind::Box { length, heading, .. } | Kind::Ramp { length, heading, .. } => {
                let f = dx * heading.sin() - dz * heading.cos(); let r = dx * heading.cos() + dz * heading.sin();
                if f.abs() > length / 2.0 + 0.01 || r.abs() > s.width / 2.0 { continue }
                match s.kind { Kind::Ramp { y0, y1, .. } => y0 + (y1 - y0) * (f / length + 0.5), Kind::Box { top, .. } => top, Kind::Arc { .. } => unreachable!() }
            }
        };
        put(Ground { y: y + s.rise(t), id, mat: s.mat, thick: s.thick, omega: 0.0, cx: 0.0, cz: 0.0, slide: s.velocity(t, on) }, below);
    }
    for s in &level.turntables {
        id += 1;
        let d = (x - s.x).hypot(z - s.z); if d > s.radius { continue }
        put(Ground { y: s.top + if d < BOSS_R { BOSS_H } else { 0.0 }, id, mat: s.mat, thick: TURNTABLE_THICK, omega: s.omega, cx: s.x, cz: s.z, slide: [0.0; 2] }, below);
    }
    for o in level.posts.iter().filter(|_| solid) {
        id += 1;
        if (x - o.pos[0]).hypot(z - o.pos[2]) < o.r + W * 0.6 { put(Ground { y: o.pos[1] + o.h / 2.0, id, mat: Mat::Wood, thick: o.h, omega: 0.0, cx: 0.0, cz: 0.0, slide: [0.0; 2] }, if (o.barrel || level.solid_posts) && o.pos[1] - o.h / 2.0 < below { f64::INFINITY } else { below }) } // solid however tall it is, as long as it starts low enough to meet the wheel
    }
    for b in level.blocks.iter().chain(&level.solids).filter(|b| solid && b.wall == 0.0) {
        id += 1; let (dx, dz) = (x - b.x, z - b.z); if dx.abs().max(dz.abs()) > b.along + b.across + 0.5 { continue } let (s, c) = b.heading.sin_cos(); let (f, r) = (dx * s - dz * c, dx * c + dz * s);
        if f.abs() < b.along + W * 0.6 && r.abs() < b.across + W * 0.6 { put(Ground { y: b.base + b.rise * f + b.h, id, mat: Mat::Wood, thick: b.h, omega: 0.0, cx: 0.0, cz: 0.0, slide: [0.0; 2] }, f64::INFINITY) }
    }
    for q in level.gates.iter().filter(|_| solid) {
        id += 1; let (dx, dz) = (x - q.x, z - q.z); if dx.abs().max(dz.abs()) > q.wide + 1.0 { continue } let (s, c) = q.heading.sin_cos(); let (f, r) = (dx * s - dz * c, dx * c + dz * s);
        if f.abs() < FENCE_THICK + W * 0.6 && r.abs() < q.wide + 0.1 && (r - q.slit(t)).abs() > q.open - W * 0.6 { put(Ground { y: q.top + FENCE_H, id, mat: Mat::Metal, thick: FENCE_H, omega: 0.0, cx: 0.0, cz: 0.0, slide: [0.0; 2] }, f64::INFINITY) }
    }
    best
}

/// Just past the gate, and on the finish deck: random courses may bend back past the line further out.
pub fn at_finish(l: &Level, x: f64, y: f64, z: f64) -> bool {
    let f = l.finish; let (dx, dz) = (x - f.x, z - f.z); let (s, c) = f.heading.sin_cos(); let past = dx * s - dz * c;
    past > 0.0 && past < 2.0 && (y - f.y).abs() < 0.3 && (dx * c + dz * s).abs() < 3.6
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crash { Topple, Fall, Log, Bonk, Sweep, Goo, Ball, /// a mousetrap
    Trap, /// something heavy from above
    Press }
#[derive(Clone, Copy, Debug)]
pub enum Event { Crash(Crash), Hop(Mat), Land { impact: f64, mat: Mat }, Bump, Win, Bounce, /// a crumbling deck starts to give
    Crack, /// rolled into sticky cheese
    Squelch, /// thrown back by a bumper
    Boing, /// a mousetrap was set off
    Click }
#[derive(Clone, Copy, Debug, Default)]
pub struct Input { pub lean: f64, pub throttle: f64, pub jump: bool }

#[derive(Clone)]
pub struct Ride {
    pub level: Arc<Level>, pub t: f64, pub events: Vec<Event>, seed: i64,
    pub x: f64, pub y: f64, pub z: f64, pub heading: f64, pub v: f64, pub vy: f64, pub lean: f64, pub lean_rate: f64, pub roll: f64, pub wx: f64, pub wz: f64,
    pub grounded: bool, pub air_t: f64, jump_t: f64, pub surface: Mat, surf_v: [f64; 2], omega: f64,
    slope: f64, pub steer: f64, pub done: bool, pub crash: Option<Crash>, pub last_top: f64, /// when each deck was first ridden on, infinite for never
    pub touched: Vec<f64>, /// when each mousetrap was last set off, infinite for never
    pub sprung: Vec<f64>, slipping: bool, sticky: bool, /// the ground touched last was a belt, which is left at the true speed
    belt: bool,
}
struct Profile { foot: f64, hit: Option<Ground>, wall: bool }

impl Ride {
    pub fn new(level: Arc<Level>) -> Self {
        let mut r = Ride { touched: vec![f64::INFINITY; level.surfaces.len()], sprung: vec![f64::INFINITY; level.traps.len()], slipping: false, sticky: false, belt: false, level, t: 0.0, events: vec![], seed: 7, x: 0.0, y: 0.0, z: 0.0, heading: 0.0, v: 0.0, vy: 0.0, lean: 0.0, lean_rate: 0.0, roll: 0.0, wx: 0.0, wz: 0.0,
            grounded: true, air_t: 0.0, jump_t: -1.0, surface: Mat::Wood, surf_v: [0.0; 2], omega: 0.0, slope: 0.0, steer: 0.0, done: false, crash: None, last_top: 0.0 };
        r.reset(r.level.checkpoints[0]); r
    }
    /// Back to a respawn point. The clock and the random seed carry on.
    pub fn reset(&mut self, cp: Spot) {
        self.x = cp.x; self.y = cp.y; self.z = cp.z; self.heading = cp.heading;
        self.v = 0.0; self.vy = 0.0; self.lean = 0.0; self.lean_rate = 0.0; self.roll = 0.0; self.wx = 0.0; self.wz = 0.0;
        self.grounded = true; self.air_t = 0.0; self.jump_t = -1.0; self.surface = Mat::Wood; self.surf_v = [0.0; 2]; self.omega = 0.0;
        self.slope = 0.0; self.steer = 0.0; self.done = false; self.crash = None; self.last_top = cp.y; self.touched.fill(f64::INFINITY); self.sprung.fill(f64::INFINITY); self.slipping = false; self.sticky = false; self.belt = false;
    }
    pub fn panic(&self) -> f64 { (((self.lean + self.lean_rate * 0.18).abs() - 0.3) / (LIMIT - 0.3)).clamp(0.0, 1.0) }
    fn rand(&mut self) -> f64 { self.seed = (self.seed * 16807) % 2147483647; self.seed as f64 / 2147483647.0 - 0.5 }
    fn fail(&mut self, c: Crash) { if self.crash.is_none() { self.crash = Some(c); self.events.push(Event::Crash(c)); } }

    /// The disc rests on the highest thing it touches along its rolling direction.
    fn profile(&self, fx: f64, fz: f64, y: f64) -> Profile {
        let mut p = Profile { foot: -1e9, hit: None, wall: false };
        for i in -4..=4 {
            let s = i as f64 * R * 0.24;
            let Some(g) = ground_at(&self.level, self.x + fx * s, self.z + fz * s, y + R * 1.7, true, self.t, &self.touched) else { continue };
            let f = g.y - (R - (R * R - s * s).sqrt());
            if g.y > y + STEP && g.y - g.thick < y + R * 1.2 {
                let ahead = if i > 0 { self.v >= 0.0 } else if i < 0 { self.v < 0.0 } else { true };
                if ahead && f - y > 0.05 { p.wall = true }
                continue;
            }
            if f > p.foot { p.foot = f; p.hit = Some(g); }
        }
        p
    }

    pub fn step(&mut self, dt: f64, input: Input) {
        if self.crash.is_some() || self.done { return }
        self.t += dt; let t = self.t;
        let (u, th) = (input.lean.clamp(-1.0, 1.0), input.throttle.clamp(-1.0, 1.0));
        self.steer += (u - self.steer) * (dt * 18.0).min(1.0);
        if input.jump { self.jump_t = t }
        let (fx, fz) = (self.heading.sin(), -self.heading.cos()); let (rx, rz) = (-fz, fx);
        let p = self.profile(fx, fz, self.y);

        if p.wall {
            if self.v.abs() > 2.6 || !self.grounded { self.v *= -0.25; return self.fail(Crash::Bonk) }
            self.v *= -0.35; self.lean_rate += self.rand() * 1.5;
            let back = if self.v == 0.0 { 1.0 } else { sign(-self.v) };
            self.x -= fx * 0.04 * back; self.z -= fz * 0.04 * back; self.events.push(Event::Bump);
        }
        // ---- vertical ----
        let (was, prev_y) = (self.grounded, self.y);
        self.vy -= G * dt; self.y += self.vy * dt;
        let mut grip = None; let level = self.level.clone(); let deck = |g: Ground| level.surfaces.get(g.id as usize - 1).map_or(Motion::Still, |s| s.motion);
        match p.hit {
            Some(o) if self.y <= p.foot + 0.035 && self.vy <= 0.5 && let Motion::Bounce { up } = deck(o) => {
                self.y = p.foot + 0.04; self.vy = up; self.grounded = false; self.air_t = COYOTE; self.jump_t = -1.0; self.last_top = o.y; self.surface = o.mat; self.surf_v = [0.0; 2]; self.omega = 0.0; self.events.push(Event::Bounce);
            }
            Some(o) if self.y <= p.foot + if was && self.vy <= 0.5 { 0.035 } else { 0.0 } => {
                let impact = -self.vy; self.y = p.foot; self.grounded = true;
                // min then max, as in the original: the cap may be below -3 only for NaN, never here
                let climb = ((self.y - prev_y) / dt).min(self.v.abs() * 0.42).max(-3.0);
                if !was { self.land(impact, o, rx, rz) }
                self.vy = if was { climb } else { 0.0 };
                self.surface = o.mat; self.omega = o.omega;
                let (sx, sz) = o.speed(self.x, self.z);
                if let m @ (Motion::Crumble { .. } | Motion::Drift { .. }) = deck(o) && self.touched[o.id as usize - 1] == f64::INFINITY { self.touched[o.id as usize - 1] = t; if let Motion::Crumble { .. } = m { self.events.push(Event::Crack) } }
                if let Motion::Slip { grip: g, .. } = deck(o) { grip = Some(g) }
                let (dvx, dvz) = (self.surf_v[0] - sx, self.surf_v[1] - sz); let belt = !level.old_belts && matches!(deck(o), Motion::Belt { .. }); let share = if self.belt { 1.0 } else { 0.6 }; self.belt = belt;
                if was && (dvx != 0.0 || dvz != 0.0) {
                    self.v += (dvx * fx + dvz * fz) * share; let side = dvx * rx + dvz * rz;
                    if side.abs() > 0.12 { self.lean_rate += (side * 0.5).clamp(-0.9, 0.9) }
                }
                self.surf_v = [sx, sz]; self.last_top = o.y; self.air_t = 0.0;
                let g1 = ground_at(&self.level, self.x + fx * 0.2, self.z + fz * 0.2, self.y + 0.3, false, t, &self.touched);
                let g0 = ground_at(&self.level, self.x - fx * 0.2, self.z - fz * 0.2, self.y + 0.3, false, t, &self.touched);
                let slope = if let (Some(a), Some(b)) = (g1, g0) { ((a.y - b.y) / 0.4).clamp(-0.5, 0.5) } else { 0.0 };
                self.slope += (slope - self.slope) * (dt * 14.0).min(1.0);
            }
            _ => { self.grounded = false; self.air_t += dt; }
        }
        // ---- hop ----
        if self.jump_t >= 0.0 && t - self.jump_t < BUFFER && (self.grounded || self.air_t < COYOTE) && self.vy < 3.2 {
            self.vy = HOP + self.vy.max(0.0) * 0.8; self.jump_t = -1.0; self.grounded = false; self.air_t = COYOTE; self.y += 0.04;
            self.events.push(Event::Hop(self.surface));
        }
        // ---- lean, turn, roll ----
        let v2 = self.v * self.v; let s = self.lean.sin(); let hold = v2 / (v2 + V0 * V0);
        if self.grounded {
            let topple = (G / H) * s * (1.0 - hold * 0.92) * (1.0 - ASSIST) - SELF_RIGHT * hold * self.lean;
            let buzz = ((t * 7.3).sin() + (t * 11.9 + 1.3).sin() + (t * 3.1 + 0.4).sin()) * WOBBLE * (0.35 + 0.65 * (1.0 - hold)) + self.rand() * self.v.abs() * 0.9;
            self.lean_rate += (topple + self.steer * CONTROL + buzz - DAMP * self.lean_rate) * dt;
            let turn = TURN_GAIN * G * self.lean.clamp(-1.0, 1.0).tan() * self.v / (v2 + V0 * V0);
            self.heading += (turn - self.omega) * dt;
            let mut a = if th > 0.0 { th * ACCEL * (1.0 - (self.v / VMAX).clamp(0.0, 1.0)) + if self.v < 0.0 { 3.0 } else { 0.0 } }
                else if th < 0.0 { if self.v > 0.05 { th * BRAKE } else { th * 3.0 * (1.0 - (self.v / VREV).clamp(0.0, 1.0)) } } else { 0.0 };
            a -= self.v * DRAG + G * 0.55 * self.slope; self.v += a * dt;
            if th <= 0.0 && self.v.abs() < 0.04 { self.v = 0.0 }
            if level.puddles.iter().any(|p| (p.x - self.x).hypot(p.z - self.z) < p.r && (p.top - self.y).abs() < 0.1) { self.v -= self.v * 2.4 * dt; if !self.sticky { self.sticky = true; self.events.push(Event::Squelch) } } else { self.sticky = false }
            if let Some(g) = grip { // the push of the wheel only slowly becomes movement
                self.wx += (fx * self.v - self.wx) * g * dt; self.wz += (fz * self.v - self.wz) * g * dt; self.slipping = true;
            } else {
                if self.slipping { self.slipping = false; let side = self.wx * rx + self.wz * rz; self.v = self.wx * fx + self.wz * fz; self.lean_rate += (side * 0.6).clamp(-1.4, 1.4) } // grip comes back with a jerk
                self.wx = fx * self.v + self.surf_v[0]; self.wz = fz * self.v + self.surf_v[1];
            }
            self.roll += self.v / R * dt;
            if self.lean.abs() > LIMIT { return self.fail(Crash::Topple) }
        } else {
            if self.belt { self.belt = false; self.v = self.wx * fx + self.wz * fz } // in the air there is no belt to be fast on
            self.lean_rate += (self.steer * AIR_CONTROL - AIR_DAMP * self.lean_rate - self.lean * 3.0) * dt; self.heading += self.steer * 0.35 * dt;
            self.roll += self.v / R * dt; self.v += th * 0.8 * dt;
            let k = 1.4 * dt; self.wx += (fx * self.v - self.wx) * k; self.wz += (fz * self.v - self.wz) * k;
            if self.y < self.last_top - 1.6 { return self.fail(Crash::Fall) }
        }
        self.lean += self.lean_rate * dt; self.x += self.wx * dt; self.z += self.wz * dt;

        // ---- wind ----
        for f in &level.fans { let [ax, az] = f.push(self.x, self.z, t); if self.grounded { self.lean_rate += (ax * rx + az * rz) * dt } else { self.wx += ax * dt; self.wz += az * dt } }
        // ---- sweeping beams ----
        for q in &level.sweepers {
            if self.y > q.top + SWEEP_H + SWEEP_R || self.y < q.top - 0.5 { continue } let (s, c) = q.angle(t).sin_cos();
            for k in [-0.42, 0.0, 0.42] {
                let (dx, dz) = (self.x + fx * k - q.x, self.z + fz * k - q.z); let along = (dx * c + dz * s).clamp(0.0, q.length);
                if (dx - along * c).hypot(dz - along * s) < SWEEP_R + W * 0.8 { let v = q.omega * along; self.wx -= s * v * 1.2; self.wz += c * v * 1.2; self.lean_rate += sign(-s * v * rx + c * v * rz) * 3.0; return self.fail(Crash::Sweep) }
            }
        }
        // ---- mousetraps ----
        for (i, q) in level.traps.iter().enumerate() {
            let (dx, dz) = (self.x - q.x, self.z - q.z); if dx.abs().max(dz.abs()) > 2.0 || self.y < q.top - 0.3 || self.y > q.top + 0.5 { continue } let (s, c) = q.heading.sin_cos();
            let on = [-0.38, 0.0, 0.38].iter().any(|k| { let (dx, dz) = (dx + fx * k, dz + fz * k); (dx * s - dz * c).abs() < TRAP_ALONG && (dx * c + dz * s).abs() < TRAP_ACROSS + W * 0.5 }); if !on { continue } let age = t - self.sprung[i];
            if !(0.0..TRAP_SHUT).contains(&age) { if self.grounded { self.sprung[i] = t; self.events.push(Event::Click) } } else if (TRAP_WAIT..TRAP_WAIT + 0.10).contains(&age) { self.vy = 2.6; self.lean_rate += self.rand() * 6.0; return self.fail(Crash::Trap) }
        }
        // ---- presses and paws: caught below while they fall, a wall afterwards ----
        for q in &level.presses {
            let (dx, dz) = (self.x - q.x, self.z - q.z); if dx.abs().max(dz.abs()) > q.across + q.along + 1.0 || self.y < q.top - 0.5 || self.y + 1.95 * self.lean.cos() < q.top + q.gap(t) { continue } let (s, c) = q.heading.sin_cos();
            if [-0.42, 0.0, 0.42].iter().any(|k| { let (dx, dz) = (dx + fx * k, dz + fz * k); (dx * s - dz * c).abs() < q.along && (dx * c + dz * s).abs() < q.across + W * 0.6 }) { let falling = q.age(t) < PRESS_FALL + 0.05; self.vy = 0.0; self.wx *= 0.3; self.wz *= 0.3; return self.fail(if falling { Crash::Press } else { Crash::Bonk }) }
        }
        // ---- padded side walls ----
        for b in level.blocks.iter().chain(&level.solids).filter(|b| b.wall != 0.0) {
            let (dx, dz) = (self.x - b.x, self.z - b.z); if dx.abs().max(dz.abs()) > b.along + 1.0 { continue } let (s, c) = b.heading.sin_cos(); let (f, r) = (dx * s - dz * c, dx * c + dz * s); let near = b.across + 0.2;
            if f.abs() > b.along || r.abs() > near + 0.4 || r * b.wall > near || self.y > b.base + b.rise * f + b.h || self.y < b.base + b.rise * f - 1.0 { continue }
            let push = (b.wall * near - r).clamp(-0.06, 0.06); self.x += c * push; self.z += s * push; let e = self.heading - b.heading; let e = e.sin().atan2(e.cos()); let e = if e.abs() > PI / 2.0 { e - sign(e) * PI } else { e }; let out = self.wx * c + self.wz * s;
            if out * b.wall < 0.0 { self.heading -= e * 1.25; let hit = out.abs(); self.wx -= c * out * 1.3; self.wz -= s * out * 1.3; self.v *= 1.0 - (hit * 0.10).min(0.4); self.lean_rate += b.wall * sign(c * rx + s * rz) * (0.35 + hit * 0.35).min(1.5); if hit > 0.6 { self.events.push(Event::Bump) } }
        }
        // ---- the rider against tall posts ----
        for o in level.posts.iter().filter(|o| level.solid_posts && !o.barrel && o.h > 1.2) {
            let k = 1.5; let (y, half) = (self.y + self.lean.cos() * k, o.h / 2.0); if (y - o.pos[1]).abs() < half && (self.x + rx * self.lean.sin() * k - o.pos[0]).hypot(self.z + rz * self.lean.sin() * k - o.pos[2]) < o.r + 0.15 { self.lean_rate *= -0.5; self.wx *= -0.2; self.wz *= -0.2; return self.fail(Crash::Bonk) }
        }
        // ---- bumpers ----
        for b in &level.bumpers {
            if self.y > b.top + BUMPER_H || self.y < b.top - 0.6 { continue } let gap = [-0.38, 0.0, 0.38].map(|k| (self.x + fx * k - b.x).hypot(self.z + fz * k - b.z)).into_iter().fold(f64::MAX, f64::min); if gap > BUMPER_R + W * 0.8 { continue }
            let (nx, nz) = (self.x - b.x, self.z - b.z); let l = nx.hypot(nz).max(1e-6); let (nx, nz) = (nx / l, nz / l);
            self.wx = nx * 3.4 + self.wx * 0.15; self.wz = nz * 3.4 + self.wz * 0.15; self.v = self.wx * fx + self.wz * fz; self.vy = 2.4; self.y += 0.05; self.grounded = false; self.air_t = COYOTE; self.jump_t = -1.0; self.surf_v = [0.0; 2]; self.lean_rate += (nx * rx + nz * rz) * 1.3; self.events.push(Event::Boing);
        }
        // ---- rolling cheese ----
        for (q, back) in level.rollers.iter().flat_map(|q| (0..VOLLEY).map(move |k| (q, k))) {
            let Some([x, z, _, _]) = q.track(t, back) else { continue }; if (x - self.x).abs() > 2.0 || (z - self.z).abs() > 2.0 { continue } let Some(([bx, by, bz], _)) = q.ball(&level, t, back) else { continue };
            let k = (by - self.y).clamp(0.0, 1.95); let (dx, dz) = (bx - self.x - rx * self.lean.sin() * k, bz - self.z - rz * self.lean.sin() * k); let along = ((dx * fx + dz * fz).abs() - if k < 1.1 { 0.35 } else { 0.0 }).max(0.0); let across = dx * rx + dz * rz;
            if (along * along + across * across + (by - self.y - k).powi(2)).sqrt() < BALL_R + 0.15 { let (s, c) = q.heading.sin_cos(); self.wx += s * 3.0; self.wz -= c * 3.0; self.vy = 1.5; self.lean_rate += sign(s * rx - c * rz) * 2.5; return self.fail(Crash::Ball) }
        }
        // ---- cheese in flight ----
        for q in &level.cannons {
            let Some([bx, by, bz]) = q.blob(t) else { continue }; let k = (by - self.y).clamp(0.0, 1.95); let (dx, dz) = (bx - self.x - rx * self.lean.sin() * k, bz - self.z - rz * self.lean.sin() * k);
            let (along, across) = (dx * fx + dz * fz, dx * rx + dz * rz); let along = (along.abs() - if k < 1.1 { 0.35 } else { 0.0 }).max(0.0);
            if (along * along + across * across + (by - self.y - k).powi(2)).sqrt() < BLOB_R + 0.17 { let (s, c) = q.heading.sin_cos(); self.wx += s * 1.6; self.wz -= c * 1.6; self.lean_rate += sign(s * rx - c * rz) * 3.0; return self.fail(Crash::Goo) }
        }
        // ---- swinging logs ----
        for q in &level.pendulums {
            let (a, dx, dz, sh, ch) = (q.angle(t), self.x - q.x, self.z - q.z, q.heading.sin(), q.heading.cos());
            let along = dx * sh - dz * ch; if along.abs() > BOB_HALF_THICK + R * 0.8 { continue }
            let across = dx * ch + dz * sh; let (bx, by) = (q.length * a.sin(), q.pivot_y - q.length * a.cos());
            let (ux, uy) = (self.lean.sin(), self.lean.cos()); let k = ((bx - across) * ux + (by - self.y) * uy).clamp(0.0, 1.95);
            if (across + ux * k - bx).hypot(self.y + uy * k - by) < BOB_R + 0.17 {
                let w = q.length * q.amp * (2.0 * PI / q.period) * ((2.0 * PI * t) / q.period + q.phase).cos();
                self.wx += ch * w * 1.1; self.wz += sh * w * 1.1; self.lean_rate += sign(w) * 3.0; return self.fail(Crash::Log);
            }
        }
        if self.grounded {
            if at_finish(&self.level, self.x, self.y, self.z) { self.done = true; self.events.push(Event::Win) }
        }
    }
    fn land(&mut self, impact: f64, o: Ground, rx: f64, rz: f64) {
        self.events.push(Event::Land { impact, mat: o.mat });
        if self.lean.abs() > LIMIT * 0.85 { return self.fail(Crash::Topple) }
        let (fx, fz) = (self.heading.sin(), -self.heading.cos()); let (sx, sz) = o.speed(self.x, self.z);
        self.v = (self.wx - sx) * fx + (self.wz - sz) * fz; let side = (self.wx - sx) * rx + (self.wz - sz) * rz;
        self.surf_v = [sx, sz]; self.lean_rate += (side * 0.55).clamp(-1.2, 1.2) + self.lean * impact.min(8.0) * 0.3 + self.rand() * impact * 0.1;
    }
}
