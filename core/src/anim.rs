//! The mouse's procedural animation, ported from js/mouse.js: stepping feet, balancing spine and arms, ears, blinks and a whipping tail.
//! All poses are in mouse space (origin between the feet, facing -Z). Rest rotations are identity.
use crate::{level::WHEEL_R, model::Model, physics::sign}; use glam::{DAffine3, DMat3, DQuat, DVec3}; use std::{collections::HashMap, f64::consts::PI};

const NT: usize = 16; const D2R: f64 = PI / 180.0;
fn v3(x: f64, y: f64, z: f64) -> DVec3 { DVec3::new(x, y, z) }
fn unit(v: DVec3) -> DVec3 { let l = v.length(); if l == 0.0 { v } else { v / l } }
fn c01(x: f64) -> f64 { x.clamp(0.0, 1.0) }
fn lerp(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }
fn lerp3(a: DVec3, b: DVec3, t: f64) -> DVec3 { a + (b - a) * t }
fn sstep(a: f64, b: f64, x: f64) -> f64 { let x = c01((x - a) / (b - a)); x * x * (3.0 - 2.0 * x) }
fn damp(a: &mut f64, b: f64, k: f64, dt: f64) { *a += (b - *a) * (1.0 - (-k * dt).exp()) }
fn hash1(n: f64) -> f64 { let s = (n * 127.1 + 311.7).sin() * 43758.5453; (s - s.floor()) * 2.0 - 1.0 }
fn noise1(x: f64) -> f64 { let i = x.floor(); let f = x - i; lerp(hash1(i), hash1(i + 1.0), f * f * (3.0 - 2.0 * f)) }
/// Pitch about X first, then roll, then yaw.
fn pyr(p: f64, y: f64, r: f64) -> DQuat { DQuat::from_rotation_y(y) * DQuat::from_rotation_z(r) * DQuat::from_rotation_x(p) }
fn basis(dir: DVec3, n: DVec3) -> DMat3 { let a = unit(dir); let b = unit(n - a * n.dot(a)); DMat3::from_cols(a, b.cross(a), b) }
fn between(a: DVec3, b: DVec3) -> DQuat { let r = a.dot(b) + 1.0; if r < 1e-8 { return DQuat::from_rotation_arc(a, b) } let c = a.cross(b); DQuat::from_xyzw(c.x, c.y, c.z, r).normalize() }
fn slerp(a: DQuat, b: DQuat, t: f64) -> DQuat {
    if t <= 0.0 { return a } if t >= 1.0 { return b } let (mut b, mut d) = (b, a.dot(b)); if d < 0.0 { b = -b; d = -d }
    if d < 0.9995 { let th = d.acos(); let s = th.sin(); a * (((1.0 - t) * th).sin() / s) + b * ((t * th).sin() / s) } else { (a * (1.0 - t) + b * t).normalize() }
}

pub struct Rig { pub names: Vec<String>, pub parent: Vec<Option<usize>>, pub rest: Vec<DVec3> }
impl Rig {
    pub fn new(m: &Model) -> Self {
        let g = &m.json; let skin = &g["skins"][0]; let joints: Vec<usize> = skin["joints"].as_array().unwrap().iter().map(|j| j.as_u64().unwrap() as usize).collect();
        let inv = m.accessor(skin["inverseBindMatrices"].as_u64().unwrap() as usize); let mut parent = vec![None; joints.len()];
        for (i, &n) in joints.iter().enumerate() { for c in g["nodes"][n]["children"].as_array().into_iter().flatten() { if let Some(k) = joints.iter().position(|&j| j as u64 == c.as_u64().unwrap()) { parent[k] = Some(i) } } }
        Rig { names: joints.iter().map(|&n| g["nodes"][n]["name"].as_str().unwrap().to_string()).collect(), parent, rest: inv.chunks_exact(16).map(|m| glam::DMat4::from_cols_slice(m).inverse().w_axis.truncate()).collect() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode { #[default] Idle, Ride, Air, Fall, Win }
#[derive(Clone, Copy, Debug, Default)]
pub struct State { pub mode: Mode, pub on_wheel: bool, pub speed: f64, pub lean: f64, pub lean_rate: f64, pub steer: f64, pub vy: f64, pub panic: f64, pub look_at: Option<DVec3>, /// lying flat over the wheel, 0 to 1
    pub duck: f64, /// how hard the wheel speeds up (or brakes, below 0)
    pub pull: f64, /// how near it is to full speed, 0 to 1
    pub rush: f64, /// how near it is to toppling over, 1 to the right and -1 to the left
    pub tip: f64, /// in the air: how near the landing is, 0 to 1
    pub reach: f64, /// in the air: 1 when there is nothing below to land on
    pub void: f64 }
/// Something that just happened to the mouse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Feel { /// thrown up at this speed, by its own hop or by a spring pad
    Jump(f64), /// came down at this speed
    Land(f64), /// nearly toppled over, but did not
    Save, Cheer, /// tipped over to this side, 1 is right
    Topple(f64), Hit }
/// Values the shaders need.
#[derive(Clone, Copy, Debug, Default)]
pub struct Life { pub breath: f64, pub drag: DVec3, pub blink: f64, pub whisk: f64, pub whisk_fwd: f64 }

/// Pose parameters that ease towards a target per mode.
#[derive(Clone, Copy, Default)]
struct Pose { pel_y: f64, pel_z: f64, p0: f64, p1: f64, p2: f64, p3: f64, pc: f64, pn: f64, ph: f64, air: f64, tuck: f64, tail_up: f64, spread: f64, groom: f64, fall: f64 }
#[derive(Default)]
struct Smooth { panic: f64, lean: f64, lrate: f64, steer: f64, speed: f64, ear_back: f64, wind: f64, yaw: f64, look: f64, gaze: f64, look_p: f64, sway: f64, duck: f64 }
/// The moves on top of the original animation. All of it is 0 while the wheel rolls along calmly.
#[derive(Clone, Copy, Default)]
struct Moves { /// how far the body is pushed down or stretched up, a spring
    sq: f64, sq_v: f64, duck_v: f64, /// speed of the last jump, how high a throw it is, and the speed now as a share of it
    vy0: f64, toss: f64, rise: f64, lift: f64, pull: f64, rush: f64, tip: f64, reach: f64, void: f64, /// 1 at the moment it happens, then running down to 0
    save: f64, cheer: f64, hit: f64, topple: f64, /// eased
    joy: f64, side: f64, limp: f64, run_ph: f64 }
#[derive(Clone, Copy)]
struct Foot { a: f64, x: f64, planted: bool, u: f64, t: f64, a0: f64, a1: f64, h: f64, h0: f64, x0: f64, x1: f64 }
struct Limb { s: f64, a: usize, b: usize, c: usize, l1: f64, l2: f64, i1: DMat3, i2: DMat3, end: usize }
#[derive(Clone, Copy, Default)]
struct Seg { dir: DVec3, vel: DVec3, des: DVec3, len: f64, rest: DVec3, bone: usize }

pub struct Animator {
    rig: Rig, id: HashMap<String, usize>, off: Vec<DVec3>, x: Vec<DVec3>, q: Vec<DQuat>, legs: [Limb; 2], arms: [Limb; 2], ankle: [DVec3; 2], feet: [Foot; 2],
    s: Pose, m: Smooth, hand_p: [DVec3; 2], hand_v: [DVec3; 2], t: f64, wheel_ph: f64, wind_ph: f64, started: bool,
    last_lift: usize, tail_side: f64, shuffle_t: f64, blink_t: f64, blink: f64, sacc_t: f64, sacc_y: f64, sacc_p: f64, twitch: [f64; 2], tw_t: f64,
    last_w: DVec3, vel_w: DVec3, acc_w: DVec3, last_v: DVec3, drag: DVec3, tail: [Seg; NT], e: Moves, pub life: Life,
}
impl Animator {
    pub fn new(rig: Rig) -> Self {
        let id: HashMap<String, usize> = rig.names.iter().cloned().enumerate().map(|(i, n)| (n, i)).collect(); let rest = &rig.rest;
        let limb = |k: usize, a: &str, b: &str, c: &str, end: &str| { let side = ["L", "R"][k]; let i = |n: &str| id[&format!("{n}{side}")]; let (a, b, c) = (i(a), i(b), i(c)); let (d1, d2) = (rest[b] - rest[a], rest[c] - rest[b]); let n = unit(d1.cross(d2));
            Limb { s: [-1.0, 1.0][k], a, b, c, l1: d1.length(), l2: d2.length(), i1: basis(d1, n).transpose(), i2: basis(d2, n).transpose(), end: i(end) } };
        let legs = [0, 1].map(|k| limb(k, "thigh", "shin", "foot", "toes")); let arms = [0, 1].map(|k| limb(k, "arm", "fore", "hand", "fing"));
        let bone: Vec<usize> = (0..NT).map(|i| id[&format!("tail{i}")]).collect();
        let tail = std::array::from_fn(|i| { let d = if i < NT - 1 { rest[bone[i + 1]] - rest[bone[i]] } else { rest[bone[i]] - rest[bone[i - 1]] }; Seg { dir: DVec3::Z, des: DVec3::Z, vel: DVec3::ZERO, len: d.length(), rest: unit(d), bone: bone[i] } });
        let off = rest.iter().zip(&rig.parent).map(|(r, p)| p.map_or(*r, |p| r - rest[p])).collect(); let n = rest.len();
        Animator { ankle: [0, 1].map(|k: usize| rest[legs[k].c] - rest[legs[k].end]), feet: [0, 1].map(|k: usize| Foot { a: 0.045, x: legs[k].s * 0.075, planted: true, u: 1.0, t: 0.12, a0: 0.0, a1: 0.0, h: 0.0, h0: 0.0, x0: 0.0, x1: 0.0 }), x: rest.clone(), q: vec![DQuat::IDENTITY; n], off, legs, arms, id, rig,
            s: Pose::default(), m: Smooth::default(), hand_p: [DVec3::ZERO; 2], hand_v: [DVec3::ZERO; 2], t: 0.0, wheel_ph: 0.0, wind_ph: 0.0, started: false, last_lift: 1, tail_side: 1.0, shuffle_t: 1.0, blink_t: 1.5, blink: 0.0, sacc_t: 0.0, sacc_y: 0.0, sacc_p: 0.0, twitch: [0.0; 2], tw_t: 1.0,
            last_w: DVec3::ZERO, vel_w: DVec3::ZERO, acc_w: DVec3::ZERO, last_v: DVec3::ZERO, drag: DVec3::ZERO, tail, e: Moves::default(), life: Life::default() }
    }
    fn place(&mut self, i: usize) { if let Some(p) = self.rig.parent[i] { self.x[i] = self.q[p] * self.off[i] + self.x[p] } }
    fn ik(&mut self, arm: bool, k: usize, target: DVec3, pole: DVec3) {
        let l = if arm { &self.arms[k] } else { &self.legs[k] }; let (a, b, c, l1, l2, i1, i2) = (l.a, l.b, l.c, l.l1, l.l2, l.i1, l.i2); self.place(a);
        let d = target - self.x[a]; let (dir, len) = (unit(d), d.length().max((l1 - l2).abs() * 1.05 + 0.01).min((l1 + l2) * 0.995)); let pole = unit(pole - dir * pole.dot(dir));
        let co = (l1 * l1 + len * len - l2 * l2) / (2.0 * l1 * len); let d1 = dir * co + pole * (1.0 - co * co).max(0.0).sqrt(); let d2 = dir * len - d1 * l1; let n = d1.cross(d2);
        self.q[a] = DQuat::from_mat3(&(basis(d1, n) * i1)); self.place(b); self.q[b] = DQuat::from_mat3(&(basis(d2, n) * i2)); self.place(c);
    }
    fn target(&self, s: &State, run: f64, pan: f64) -> Pose {
        let mut g = Pose { pel_y: 0.236, pel_z: 0.10, p0: 50.0, p1: 62.0, p2: 72.0, p3: 70.0, pc: 54.0, pn: 24.0, ph: 6.0, air: 0.0, tuck: 0.0, tail_up: 0.25, spread: 0.65, groom: 0.0, fall: 0.0 };
        match s.mode {
            Mode::Ride => { g.pel_y -= 0.02 * run + 0.045 * pan; g.p1 -= 6.0 * run + 6.0 * pan; g.p2 -= 8.0 * run + 9.0 * pan; g.p3 -= 10.0 * run + 10.0 * pan; g.pc -= 10.0 * run + 9.0 * pan; g.pn -= 6.0 * run; g.pel_z += 0.012 * run + 0.012 * pan; g.spread = 0.9 + 0.1 * pan }
            Mode::Idle | Mode::Win => { g.pel_y = 0.226; g.spread = 0.12; g.p2 = 74.0; g.p3 = 72.0; g.pc = 58.0; let c = (self.t + 2.2) % 9.5; if c > 5.2 && c < 8.6 { g.groom = 1.0 } } // washes its face now and then
            Mode::Air => { let up = (s.vy / 5.0).clamp(-1.0, 1.0); g = Pose { air: 1.0, pel_y: 0.30, p0: 58.0 + 8.0 * up, p1: 68.0, p2: 74.0, p3: 74.0, pc: 70.0, pn: 42.0, ph: 14.0 * up, spread: 1.0, tail_up: 1.0, tuck: if up > 0.0 { 0.0 } else { 0.35 }, ..g } }
            Mode::Fall => g = Pose { air: 1.0, fall: 1.0, pel_y: 0.27, p0: 30.0, p1: 40.0, p2: 52.0, p3: 56.0, pc: 44.0, pn: 20.0, ph: -6.0, spread: 1.0, tail_up: 0.6, ..g },
        }
        g
    }
    fn step_feet(&mut self, dt: f64, v: f64, flying: bool) {
        let t = self.t; let neutral = 0.05; let spd = v.abs(); let step = (0.05 + spd * 0.045).clamp(0.05, 0.135); self.shuffle_t -= dt;
        for i in 0..2 {
            let o = self.feet[1 - i]; let f = &mut self.feet[i]; let side = self.legs[i].s;
            if self.s.air > 0.6 && flying { f.planted = true; damp(&mut f.a, neutral + if i == 1 { 0.012 } else { -0.012 }, 10.0, dt); damp(&mut f.h, 0.0, 10.0, dt); continue }
            if f.planted {
                f.a += v * dt; damp(&mut f.h, 0.0, 40.0, dt); let e = f.a - neutral; let late = e * if v == 0.0 { 1.0 } else { sign(v) }; let free = o.planted || (o.u > 0.55 && spd > 1.5);
                let lazy = spd < 0.15 && self.shuffle_t < 0.0 && o.planted && i == ((t * 3.0).floor() as usize & 1);
                let due = late > step * if spd > 1.5 { 0.6 } else { 1.0 } && if spd > 1.5 { self.last_lift != i } else { e * (o.a - neutral) <= e * e + 1e-6 };
                if free && (due || lazy) {
                    self.last_lift = i; f.planted = false; f.u = 0.0; f.a0 = f.a; f.t = if lazy { 0.13 } else { (step * 1.25 / spd.max(0.6)).clamp(0.055, 0.17) }; f.h0 = if lazy { 0.010 } else { (0.018 + spd * 0.004).clamp(0.0, 0.034) };
                    f.a1 = if lazy { neutral + hash1(t * 7.1) * 0.022 } else { neutral - sign(v) * step * 0.92 }; f.x1 = side * (0.072 + hash1(t * 3.3 + i as f64) * 0.007 + 0.012 * self.m.panic) - self.m.lean.clamp(-0.5, 0.5) * 0.03; f.x0 = f.x;
                    if lazy { self.shuffle_t = 0.5 + (hash1(t) + 1.0) * 0.9 }
                } else if late > step * 1.9 { f.a = neutral + sign(v) * step * 1.9 } // faster than legs can go: the paw skids
            } else { f.u = (f.u + dt / f.t).min(1.0); let e = f.u * f.u * (3.0 - 2.0 * f.u); f.a = lerp(f.a0, f.a1, e); f.x = lerp(f.x0, f.x1, e); f.h = (PI * f.u).sin() * f.h0; if f.u >= 1.0 { f.planted = true; f.h = 0.0 } }
        }
    }

    /// Tells the mouse what just happened, for it to react to over the next moments.
    pub fn feel(&mut self, f: Feel) { let e = &mut self.e; match f { Feel::Jump(v) => { e.vy0 = v; e.toss = sstep(6.5, 9.0, v); e.sq_v -= 4.2 } Feel::Land(v) => e.sq_v -= (v * 0.36).min(3.2), Feel::Save => { e.save = 1.0; e.sq_v -= 1.5 } Feel::Cheer => e.cheer = 1.0, Feel::Topple(side) => e.topple = side, Feel::Hit => e.hit = 1.0 } }
    /// Stands calmly again after a cut, as if nothing had happened.
    pub fn settle(&mut self) { self.started = false; self.e = Moves::default() }
    /// Eases everything the moves are made of.
    fn step_moves(&mut self, dt: f64, st: &State) {
        let (air, fall, still, s_air) = (st.mode == Mode::Air, st.mode == Mode::Fall, st.mode == Mode::Win, self.s.air); let (e, m) = (&mut self.e, &mut self.m);
        if !fall { e.topple = 0.0 } if !air && s_air < 0.05 { e.vy0 = 0.0; e.toss = 0.0; e.rise = 1.0 } if !still { e.cheer = 0.0 }
        damp(&mut e.pull, (st.pull / 4.0).clamp(-1.0, 1.0), 7.0, dt); damp(&mut e.rush, st.rush, 5.0, dt); damp(&mut e.tip, st.tip, 10.0, dt); damp(&mut e.reach, if air { st.reach } else { 0.0 }, 16.0, dt); damp(&mut e.void, st.void, 11.0, dt); damp(&mut e.side, e.topple, 9.0, dt); damp(&mut e.limp, (e.hit > 0.0) as u8 as f64, if e.hit > 0.0 { 22.0 } else { 6.0 }, dt); damp(&mut e.joy, (e.cheer > 0.0) as u8 as f64, 7.0, dt);
        if air && e.vy0 > 0.0 { damp(&mut e.rise, (st.vy / e.vy0).clamp(-1.0, 1.0), 30.0, dt) } let up = e.rise; damp(&mut e.lift, if air { (1.0 - up * up).max(0.0) * (0.13 + 0.08 * e.toss) * (1.0 - e.reach) } else { 0.0 }, 14.0, dt); // off the wheel and back to it
        e.save = (e.save - dt / 1.2).max(0.0); e.cheer = (e.cheer - dt / 3.2).max(0.0); e.hit = (e.hit - dt / 0.35).max(0.0); e.run_ph += dt * 27.0;
        let goal = if air { 0.05 * e.rise.max(0.0) * c01(e.vy0) } else { 0.06 * e.joy * (self.t * 13.0).sin() }; let (k, c) = if air { (300.0, 17.0) } else { (110.0, 9.0) }; let hd = dt / 4.0; // stretches while it rises, bobs while it cheers; quick to jump, slow to get up from a landing
        for _ in 0..4 { e.sq_v += ((goal - e.sq) * k - e.sq_v * c) * hd; e.sq += e.sq_v * hd; e.duck_v += ((st.duck - m.duck) * 190.0 - e.duck_v * 20.0) * hd; m.duck += e.duck_v * hd }
    }

    /// `at` is where the mouse stands in the world.
    pub fn update(&mut self, dt: f64, st: &State, at: DAffine3) {
        let dt = dt.min(0.05); let (v, pan) = (st.speed.clamp(-14.0, 14.0), c01(st.panic)); self.t += dt; let t = self.t; let r = WHEEL_R;
        let (air, fall) = (st.mode == Mode::Air, st.mode == Mode::Fall); let calm = matches!(st.mode, Mode::Idle | Mode::Win); let run = sstep(0.4, 5.0, v.abs());
        let g = self.target(st, run, pan); if !self.started { self.s = g }
        { let k = if fall || air { 11.0 } else { 9.0 }; let s = &mut self.s;
          for (a, b) in [(&mut s.pel_y, g.pel_y), (&mut s.pel_z, g.pel_z), (&mut s.p0, g.p0), (&mut s.p1, g.p1), (&mut s.p2, g.p2), (&mut s.p3, g.p3), (&mut s.pc, g.pc), (&mut s.pn, g.pn), (&mut s.ph, g.ph), (&mut s.tuck, g.tuck), (&mut s.tail_up, g.tail_up), (&mut s.spread, g.spread), (&mut s.fall, g.fall)] { damp(a, b, k, dt) }
          damp(&mut s.air, g.air, if g.air != 0.0 { 16.0 } else { 24.0 }, dt); damp(&mut s.groom, g.groom, 6.0, dt); }
        { let m = &mut self.m; damp(&mut m.panic, pan, 9.0, dt); damp(&mut m.lean, st.lean, 12.0, dt); damp(&mut m.lrate, st.lean_rate.clamp(-4.0, 4.0), 12.0, dt); damp(&mut m.steer, st.steer, 7.0, dt); damp(&mut m.speed, st.speed, 6.0, dt);
          damp(&mut m.wind, match st.mode { Mode::Ride => sstep(0.45, 0.85, pan), Mode::Fall => 0.7, _ => 0.0 }, 7.0, dt); damp(&mut m.ear_back, c01(pan * 0.9 + if air { 0.5 } else { 0.0 } + if fall { 0.8 } else { 0.0 } + m.speed.abs() * 0.035 + m.duck * 0.6), 8.0, dt); }
        self.step_moves(dt, st);
        self.step_feet(dt, v, air || fall); let sway = (self.feet[0].h - self.feet[1].h) * 22.0; damp(&mut self.m.sway, sway, 22.0, dt); // weight follows the supporting foot

        // ---- spine
        let mut s = self.s; let e = self.e; let (void, side, limp, joy, pull, reach) = (e.void, e.side, e.limp, e.joy, e.pull * (1.0 - s.air), e.reach); let (go, brake, rush) = (pull.max(0.0), (-pull).max(0.0), e.rush * (1.0 - s.air) * (1.0 - self.m.duck).max(0.0)); let tip = e.tip * (1.0 - s.air); let (near, over) = (sstep(0.12, 0.85, tip.abs()), (tip * 5.0).clamp(-1.0, 1.0)); // `over`: the side it tips to
        let leap = s.air * (1.0 - s.fall) * sstep(0.0, 1.0, e.vy0); let rise = e.rise; let (top, down, toss) = (leap * sstep(0.9, 0.35, rise.abs()), leap * sstep(0.1, -0.6, rise), e.toss);
        let q = 1.0 - e.save; let phew = if e.save > 0.0 { sstep(0.0, 0.15, q) * sstep(1.0, 0.8, q) * (1.0 - s.air) } else { 0.0 }; let shake = |late: f64| phew * sstep(0.2, 0.35, q) * (q * 50.0 - late).sin(); // a sigh, then shakes itself from hips to ears
        let hold = sstep(0.0, 0.5, self.m.duck); // paws grab the wheel first and let go last
        { let mut to = |k: f64, [y, z, p0, p1, p2, p3, pc, pn, ph]: [f64; 9]| for (a, b) in [(&mut s.pel_y, y), (&mut s.pel_z, z), (&mut s.p0, p0), (&mut s.p1, p1), (&mut s.p2, p2), (&mut s.p3, p3), (&mut s.pc, pc), (&mut s.pn, pn), (&mut s.ph, ph)] { *a = lerp(*a, b, k) };
          if self.m.duck > 0.001 { to(sstep(0.2, 1.0, self.m.duck), [0.165, 0.17, 14.0, 8.0, 6.0, 10.0, 14.0, 20.0, 8.0]) }
          if top > 0.0 { to(top, [0.28, 0.10, 28.0, 42.0, 58.0, 66.0, 60.0, 34.0, 4.0]); to(top * toss, [0.30, 0.12, 14.0, 14.0, 20.0, 26.0, 24.0, 30.0, 16.0]) } }
        let bend = e.sq / 0.12; let sq = 0.12 * bend.tanh(); s.pel_y += sq + e.lift + 0.02 * brake - 0.02 * go - (0.035 + 0.015 * self.m.sway.abs()) * rush; s.pel_z += 0.07 * brake - 0.03 * go; let low = (-bend).max(0.0).tanh(); let bend = bend.tanh() * 38.0 + brake * 24.0 - go * 30.0 - rush * 22.0 + joy * 8.0 + limp * 22.0 + phew * 6.0; s.p0 += bend * 0.6; s.p1 += bend; s.p2 += bend; s.p3 += bend * 0.8; s.pc += bend * 0.7; s.pn += bend * 0.3; s.ph += limp * 26.0 - down * 16.0 + void * (40.0 * s.fall - 16.0) + joy * 10.0;
        let ff = s.fall * (1.0 - 0.6 * void) * (1.0 - 0.5 * limp); let fl = |a: f64, b: f64| ff * noise1(t * a + b); let l = self.m.lean.clamp(-0.9, 0.9); let br = (t * 15.5).sin(); let counter = l * (0.62 + 0.30 * near) + self.m.lrate * 0.035 - side * 0.45 + self.m.sway * 0.14 * rush + void * 0.32 * (t * 11.0).sin() + shake(0.8) * 0.24;
        let wob = noise1(t * 1.7) * 0.03 + noise1(t * 4.1 + 9.0) * 0.02 * (1.0 + 2.0 * self.m.panic); let run2 = run * (1.0 - s.air);
        self.sacc_t -= dt; if self.sacc_t < 0.0 { self.sacc_t = 0.5 + hash1(t * 1.9).abs() * 1.6; let am = if calm { 1.0 } else { 0.35 * (1.0 - self.m.panic) }; self.sacc_y = hash1(t * 5.7) * 0.55 * am; self.sacc_p = hash1(t * 8.3) * 9.0 * am }
        let gaze = st.look_at.map_or(0.0, |p| { let p = at.inverse().transform_point3(p); (-p.x).atan2(-p.z).clamp(-1.15, 1.15) * 0.62 });
        { let m = &mut self.m; damp(&mut m.look, self.sacc_y * if st.look_at.is_some() { 0.3 } else { 1.0 }, 14.0, dt); damp(&mut m.gaze, gaze, 5.0, dt); damp(&mut m.look_p, self.sacc_p, 14.0, dt); damp(&mut m.yaw, -m.steer * 0.34, 8.0, dt); }
        let (yaw, sway, look, gaze, look_p, lrate, panic) = (self.m.yaw, self.m.sway, self.m.look, self.m.gaze, self.m.look_p, self.m.lrate, self.m.panic); let bob = s.groom * (t * 21.0).sin() * 2.0;
        let [pelvis, neck, head, jaw] = ["pelvis", "neck", "head", "jaw"].map(|n| self.id[n]);
        self.x[pelvis] = v3(sway * (0.010 + 0.014 * rush) - l * 0.035 - over * near * 0.03 + wob * 0.12, s.pel_y + sway.abs() * 0.006 + br * 0.0012 + run2 * (t * 33.0).sin() * 0.002, s.pel_z);
        self.q[pelvis] = pyr((s.p0 + noise1(t * 2.3) * 1.5 + fl(2.1, 3.0) * 28.0) * D2R, yaw * 0.12 + sway * 0.05, counter * 0.22 - sway * 0.05 - shake(0.0) * 0.26 + fl(1.7, 7.0) * 0.4);
        for (j, (n, p, y, c)) in [("spine1", s.p1, 0.25, 0.40), ("spine2", s.p2, 0.4, 0.58), ("spine3", s.p3, 0.58, 0.78), ("chest", s.pc, 0.72, 0.92)].into_iter().enumerate() { let (i, j) = (self.id[n], j as f64); self.place(i);
            self.q[i] = pyr((p - bob * j * 0.2 + s.groom * -4.0 * j + fl(2.3, j * 5.0) * (16.0 + 6.0 * j)) * D2R, yaw * y - sway * 0.03 * j + fl(2.9, j * 3.0 + 1.0) * 0.3, counter * c + wob * (j + 1.0) * 0.35 + fl(2.2, j + 20.0) * 0.45) }
        self.place(neck); self.q[neck] = pyr((s.pn - s.groom * 14.0 + look_p * 0.4) * D2R, yaw * 0.95 + look * 0.45 + gaze * 0.5 - over * near * 0.12, l * 0.8 + wob - side * 0.3);
        let scare = near.max(void).max(limp).max(side.abs()).max(joy * 0.7).max(top * toss * 0.6); let sniff = (t * 46.0).sin() * (0.4 + 0.6 * noise1(t * 0.9 + 4.0).max(0.0)); self.place(head);
        self.q[head] = pyr((s.ph + look_p - s.groom * 26.0 + bob + sniff * 0.7 + fl(3.1, 40.0) * 22.0) * D2R, yaw * 1.25 + look + gaze - over * near * 0.22 + void * 0.3 * (t * 9.0).sin() + fl(2.7, 50.0) * 0.5, l * 0.92 - side * 0.35 + shake(1.6) * 0.42 + joy * (t * 6.5).sin() * 0.16 + lrate * 0.02 + noise1(t * 0.8 + 3.0) * 0.06); let qh = self.q[head];
        self.place(jaw); self.q[jaw] = qh * DQuat::from_rotation_x(-(0.02 + 0.03 * sniff.max(0.0)) * (1.0 + 2.0 * ff) - 0.28 * scare);

        // ---- ears
        self.tw_t -= dt; if self.tw_t < 0.0 { self.tw_t = 0.35 + hash1(t * 2.7).abs() * 1.7; self.twitch[(hash1(t * 9.0) > 0.0) as usize] = 1.0 }
        let eb = self.m.ear_back + 0.35 * go + 0.9 * rush - 0.8 * brake - 0.5 * phew.max(joy) - 0.45 * top + 1.0 * sstep(0.2, 1.0, self.m.duck);
        for (k, n) in ["earL", "earR"].into_iter().enumerate() { let i = self.id[n]; let sd = [-1.0, 1.0][k]; self.twitch[k] = (self.twitch[k] - dt * 5.0).max(0.0); self.place(i); let k_ = k as f64; let tw = (self.twitch[k] * PI * 2.0).sin() * 0.22 * self.twitch[k];
            self.q[i] = qh * pyr(eb * 0.62 + tw + noise1(t * 0.7 + k_ * 9.0) * 0.07 + fl(5.0, k_) * 0.3, sd * (0.50 - eb * 0.45 + 0.06 * noise1(t * 0.6 + k_ * 5.0)), -sd * (0.24 + eb * 0.12) + shake(2.6) * 0.5) }

        // ---- hind legs
        for i in 0..2 {
            let f = self.feet[i]; let k = i as f64; let (out, foot, toes, hip) = (self.legs[i].s, self.legs[i].c, self.legs[i].end, self.legs[i].a);
            let (pos, nrm) = if st.on_wheel { let th = f.a / r; (v3(f.x, r * th.cos() - r + f.h, -r * th.sin()), -th) } else { (v3(f.x, f.h, -f.a), 0.0) };
            let lifted = c01(f.h / 0.03); let heel = -(0.20 * run2 + 0.10 + 0.5 * lifted + 0.12 * panic - 0.45 * brake) * if calm { 0.5 } else { 1.0 };
            let mut qf = pyr(nrm + heel, -out * 0.12, 0.0); let mut goal = qf * self.ankle[i] + pos; goal.y += self.rig.rest[toes].y;
            if s.air > 0.001 { // dangling or stretched in the air, relative to the hips
                self.place(hip); let sw = (t * 9.0 + k * 2.4).sin(); let to = v3(out * (0.095 + 0.03 * ff), -0.235 + 0.07 * s.tuck + 0.02 * sw + fl(4.3, k * 11.0) * 0.10, 0.045 + 0.02 * sw * out - 0.05 * s.tuck + fl(3.7, k * 7.0 + 2.0) * 0.16) ; let mix = |a: &mut DVec3, b: DVec3, k: f64| *a += (b - *a) * k; let mut to = to; let beat = e.run_ph + k * PI;
                mix(&mut to, lerp3(v3(out * 0.085, -0.275, 0.10), v3(out * 0.10, -0.25, -0.01), sstep(0.3, -0.5, rise)), leap); // trailing behind on the way up, reaching ahead on the way down
                mix(&mut to, lerp3(v3(out * 0.13, -0.05, -0.05), v3(out * 0.23, -0.12, 0.10 + 0.08 * (t * 7.0 + k * PI).sin()), toss), top);
                mix(&mut to, v3(out * 0.13, -0.17 + 0.10 * beat.sin(), 0.02 + 0.16 * beat.cos()), void); mix(&mut to, v3(out * 0.13 - side * 0.09, -0.19 + 0.05 * (t * 15.0 + k * 2.0).sin(), 0.03 + 0.07 * (t * 13.0 + k * 3.0).cos()), side.abs() * 0.8); mix(&mut to, v3(out * 0.16, -0.19, -0.11), limp);
                let near = 1.0 - 0.85 * reach; let point = -0.95 + 0.8 * top * (1.0 - toss) + 0.5 * void * beat.sin(); goal += (to + self.x[pelvis] - goal) * (sstep(0.0, 1.0, s.air) * near); qf = slerp(qf, pyr(point + fl(4.0, k) * 0.6, -out * 0.1, 0.0), s.air * near);
            }
            let up = sstep(0.45, 0.9, e.tip.abs()) * c01(-out * e.tip * 5.0); if up > 0.0 { let to = self.x[pelvis] + v3(out * 0.27, -0.05 + 0.025 * (t * 12.0).sin(), 0.0); goal += (to - goal) * up; qf = slerp(qf, pyr(-0.7, -out * 0.5, out * 0.5), up) } // the uphill leg goes out as a counterweight
            if st.on_wheel && leap.max(void).max(up) > 0.001 { let toe = goal - qf * self.ankle[i]; goal.y += ((r * r - toe.z * toe.z).max(0.0).sqrt() - r + 0.012 - toe.y).max(0.0) } // never into the wheel
            let busy = leap.max(void).max(near).max(up).max(go).max(brake).max(rush).max(phew).max(self.m.duck).min(1.0).max(sstep(0.0, 0.03, e.sq.abs())); let knee = lerp3(lerp3(v3(out * 0.62, 0.35, -1.0), v3(out * 1.3, 0.5, -0.2), busy), v3(out * 0.1, 0.7, -0.9), up); // the knee points outwards in a move, so that no pose turns it inside out
            self.place(hip); let high = (goal.y - self.x[hip].y + 0.07).max(0.0) * busy * (1.0 - up) * (1.0 - s.air); goal.y -= high; qf = slerp(qf, pyr(nrm, -out * 0.12, 0.0), c01(high / 0.04)); self.ik(false, i, goal, knee); self.q[foot] = qf;
            self.place(toes); self.q[toes] = pyr(lerp(nrm - lifted * 0.35, -0.7 + fl(5.0, k) * 0.4, s.air * (1.0 - 0.85 * reach)), -out * 0.12, 0.0);
        }

        // ---- forelimbs: targets follow the chest's place and heading but not its pitch
        self.wind_ph += dt * (11.0 + 7.0 * panic) * if fall { 0.8 } else { 1.0 }; self.wheel_ph += dt * (6.0 + run * 14.0); let wind = self.m.wind;
        let tq = pyr(0.0, yaw * 0.72, counter * 0.75); for i in 0..2 { self.place(self.arms[i].a) }
        for i in 0..2 {
            let (sd, sh, hd_, fing) = (self.arms[i].s, self.arms[i].a, self.arms[i].c, self.arms[i].end); let k = i as f64; let sp = s.spread; let up = -sd * (l * 0.16 + lrate * 0.03); // the uphill paw goes up
            let mut h = v3(sd * lerp(0.012, 0.175, sp), lerp(-0.105, -0.065, sp) + up + noise1(t * 2.2 + k * 31.0) * 0.012, lerp(-0.135, -0.065, sp) + noise1(t * 1.9 + k * 17.0) * 0.01);
            h.y += run2 * (self.wheel_ph + k * PI).sin() * 0.014; let mix = |h: &mut DVec3, to: DVec3, k: f64| *h += (to - *h) * k;
            if s.air > 0.01 && !fall { mix(&mut h, v3(sd * 0.105, 0.115, -0.16), s.air * 0.85); mix(&mut h, lerp3(v3(sd * 0.15, 0.17, -0.05), v3(sd * 0.20, 0.12, -0.03), sstep(0.3, -0.5, rise)), leap); mix(&mut h, lerp3(v3(sd * 0.20, 0.06, -0.09), v3(sd * 0.23, 0.05 + 0.06 * (t * 8.0 + k * 2.0).sin(), -0.03), toss), top) }
            if wind > 0.01 { let w = self.wind_ph + if i == 1 { 0.0 } else { 2.2 }; mix(&mut h, v3(sd * (0.115 + 0.04 * w.cos()), 0.02 + 0.13 * w.sin(), -0.075 - 0.09 * w.cos()), wind) } if brake > 0.01 { mix(&mut h, v3(sd * 0.21, 0.09, -0.07), brake * 0.9 * (1.0 - wind)) }
            if rush > 0.01 { mix(&mut h, v3(sd * 0.19, -0.05 + 0.02 * (t * 23.0 + k).sin(), 0.09), rush * 0.9 * (1.0 - wind)) } if go > 0.01 { let w = self.wheel_ph + k * PI; mix(&mut h, v3(sd * 0.18, -0.01 + 0.10 * w.sin(), -0.03 + 0.09 * w.cos()), go * 0.9 * (1.0 - wind)) } // pumps to speed up, then lets them trail
            if near > 0.01 { let w = self.wind_ph * sd + 1.1 * k; mix(&mut h, v3(sd * (0.18 + 0.05 * w.cos()), 0.04 - sd * over * 0.05 + 0.16 * w.sin(), -0.03), near * 0.9) } // the arms go round where they can be seen from behind
            if low > 0.01 { mix(&mut h, v3(sd * 0.20, -0.09, 0.05), low * 0.8 * (1.0 - near)) }
            if ff > 0.01 { mix(&mut h, v3(sd * (0.12 + 0.07 * noise1(t * 5.0 + k * 9.0)), 0.14 * noise1(t * 4.4 + k * 13.0), -0.10 + 0.11 * noise1(t * 4.9 + k * 21.0)), ff * 0.7) }
            if void > 0.01 { mix(&mut h, { let w = e.run_ph * 0.8 + k * 2.4; v3(sd * (0.16 + 0.07 * w.cos()), 0.05 + 0.20 * w.sin(), -0.03) }, void * (1.0 - limp)) } if side.abs() > 0.01 { mix(&mut h, v3(side * 0.12 + sd * 0.07, 0.14 + 0.05 * (t * 17.0 + k * 2.0).sin(), -0.09), side.abs()) } if limp > 0.01 { mix(&mut h, v3(sd * 0.21, 0.13, 0.03), limp) }
            if joy > 0.01 { mix(&mut h, v3(sd * (0.17 + 0.03 * (t * 13.0).cos()), 0.16 + 0.05 * (t * 13.0 + k * PI).sin(), -0.02), joy) }
            h = tq * h + self.x[sh]; if hold > 0.01 { let to = v3(sd * 0.172, -0.012 + 0.008 * noise1(t * 9.0 + k * 5.0), self.x[sh].z - 0.055); mix(&mut h, to, hold) } // holding on to both edges of the wheel
            if s.groom > 0.01 { let w = t * 21.0 + if i == 1 { 0.5 } else { 0.0 }; let to = qh * v3(sd * (0.046 + 0.012 * w.sin()), -0.140 + 0.026 * w.cos(), -0.125 + 0.018 * w.sin()) + self.x[head]; mix(&mut h, to, sstep(0.0, 1.0, s.groom)) }
            if !self.started { self.hand_p[i] = h } // light spring so paws never snap
            let hd = dt / 2.0; for _ in 0..2 { self.hand_v[i] = (self.hand_v[i] + (h - self.hand_p[i]) * ((420.0 + 1300.0 * void) * hd)) * ((-34.0 - 26.0 * void) * hd).exp(); self.hand_p[i] += self.hand_v[i] * hd }
            self.ik(true, i, self.hand_p[i], tq * v3(sd * (0.55 + 0.35 * wind), -0.8, 0.45));
            // paws hang from the wrist when relaxed, open out when balancing
            let ex = sp.max(s.air).max(joy); let open = tq * pyr(lerp(-1.05, -0.15, ex) + (wind + ff) * 0.5 * (self.wind_ph + k).sin(), -sd * lerp(-0.25, 0.55, ex), -sd * 0.25 * ex);
            let q = slerp(open, qh * pyr(0.9, sd * 0.9, sd * 0.5), s.groom); self.q[hd_] = q; self.place(fing); self.q[fing] = q * DQuat::from_rotation_x(lerp(-0.55, 0.12, ex) - 0.25 * s.groom + noise1(t * 3.0 + k * 7.0) * 0.08);
        }

        // ---- world motion, for tail and fur drag
        let wq = DQuat::from_mat3(&at.matrix3); let wqi = wq.inverse(); let wp = at.transform_point3(v3(0.0, 0.35, 0.0));
        let jump = !self.started || wp.distance(self.last_w) > 1.5; if jump { self.last_w = wp; self.last_v = DVec3::ZERO; self.vel_w = DVec3::ZERO }
        if dt > 0.0 { let to = (wp - self.last_w) / dt; self.vel_w += (to - self.vel_w) * (1.0 - (-20.0 * dt).exp()); let to = (self.vel_w - self.last_v) / dt; self.acc_w += (to - self.acc_w) * (1.0 - (-14.0 * dt).exp()); self.last_v = self.vel_w; self.last_w = wp }
        let mut d = wqi * (self.vel_w * -0.035 + self.acc_w * -0.012); let dl = d.length(); if dl > 0.55 { d *= 0.55 / dl } self.drag += (d - self.drag) * (1.0 - (-12.0 * dt).exp());
        self.life.drag = self.drag + DVec3::X * shake(1.0) * 0.4 + v3(noise1(t * 3.1), noise1(t * 2.7 + 5.0), noise1(t * 3.7 + 11.0)) * (0.035 + 0.02 * self.m.speed.abs());
        self.update_tail(dt, at, wq, l, jump, st.on_wheel && !air && !fall, [go, brake, rush, void, shake(3.0)]);

        // ---- small life signs
        self.life.breath = (br * 0.5 + 0.5) * 0.0045 * (1.0 + 0.6 * panic + 0.3 * run); self.blink_t -= dt; if self.blink_t < 0.0 { self.blink_t = 1.6 + hash1(t * 3.9).abs() * 4.0; self.blink = 1.0 } self.blink = (self.blink - dt * 6.5).max(0.0);
        let lid = (self.blink.min(1.0) * PI).sin().max(ff * 0.25).max(limp).max(phew * sstep(0.95, 0.8, q)); self.life.blink = lid - scare * (1.0 - lid).max(0.0); self.life.whisk = t * 38.0; self.life.whisk_fwd = (t * 7.0).sin() * 0.5 + noise1(t * 1.2) - self.m.speed * 0.12 - 0.8 * go + 1.2 * brake; self.started = true;
    }

    /// The tail is a chain of directions on damped springs, so it lags and whips but cannot fold.
    fn update_tail(&mut self, dt: f64, at: DAffine3, wq: DQuat, l: f64, jump: bool, rests: bool, [go, brake, rush, void, shake]: [f64; 5]) {
        let t = self.t; let (near, duck) = (sstep(0.12, 0.85, self.e.tip.abs()) * (1.0 - self.s.air), self.m.duck); let (panic, lrate, tail_up) = (self.m.panic, self.m.lrate, self.s.tail_up); let first = self.tail[0].bone; self.place(first); let base = at.transform_point3(self.x[first]);
        let to = if l.abs() > 0.08 { -sign(l) } else { sign(if self.tail_side == 0.0 { 1.0 } else { self.tail_side }) }; damp(&mut self.tail_side, to, 2.2, dt); let tail_side = self.tail_side;
        let n = (dt * 150.0).ceil().max(1.0); let hd = dt / n; let swish = noise1(t * 0.55 + 2.0) * 0.10 + (t * 1.3).sin() * 0.035; let side = (-l * 1.25 - lrate * 0.16).clamp(-1.1, 1.1);
        let shape = |i: usize| { // droops off the rump, then sweeps out to one side and up
            let u = i as f64 / (NT - 1) as f64; let up = if tail_up > 0.3 { sstep(0.3, 1.0, tail_up) } else { 0.0 }; let el = lerp(-20.0 - 24.0 * sstep(0.0, 0.4, u) + 72.0 * sstep(0.4, 1.0, u), 18.0 + 42.0 * (u * 2.6).sin(), up) * D2R - 0.25 * panic * (1.0 - u);
            let az = side * (0.45 + 0.6 * u) + swish * (0.6 + u * 1.6) + 0.95 * u * tail_side + 0.10 * (0.5 + panic * 1.5) * (t * 2.4 - i as f64 * 0.5).sin() * (0.3 + u) + near * 0.35 * (t * 9.0 - u * 2.0).sin(); let el = lerp(el, 0.12, sstep(0.0, 1.0, duck) * 0.9);
            let el = lerp(lerp(el, -0.05, go * 0.6), 0.10 + 0.30 * u * (t * 21.0 - u * 5.0).sin(), rush * 0.9); let el = lerp(el, 0.5 + 0.9 * u, brake * 0.9) + void * 0.6 * (t * 12.0 - u * 3.0).cos(); let az = az * (1.0 - 0.6 * rush.max(brake)) + void * 1.3 * (0.3 + u) * (t * 12.0 - u * 3.0).sin() + shake * 0.9 * (0.4 + u); // streams out at speed, goes up to brake, whips on the way down
            v3(az.sin() * el.cos(), el.sin(), az.cos() * el.cos()) };
        let mut drift = self.vel_w * -0.05 + self.acc_w * -0.006; if drift.length() > 0.8 { drift = drift.normalize() * 0.8 }
        for _ in 0..n as usize { for i in 0..NT {
            let u = i as f64 / (NT - 1) as f64; let mut want = wq * shape(i) + drift * (0.25 + 0.75 * u); if i > 0 { want += (self.tail[i - 1].dir - self.tail[i - 1].des) * 0.8 } let want = unit(want);
            let before = if i > 0 { Some(self.tail[i - 1].dir) } else { None }; let s = &mut self.tail[i]; s.des = want; if jump { s.dir = want; s.vel = DVec3::ZERO; continue }
            s.vel = (s.vel + (want - s.dir) * (lerp(700.0, 130.0, u.sqrt()) * hd)) * (-lerp(38.0, 13.0, u) * hd).exp(); s.dir = unit(s.dir + s.vel * hd);
            if let Some(p) = before { let c = s.dir.dot(p); if c < 0.90 { let out = unit(s.dir - p * c); s.dir = p * 0.90 + out * (1.0f64 - 0.90 * 0.90).sqrt(); s.vel *= 0.7 } }
        } }
        let mut tp = [base; NT + 1]; let inv = at.inverse(); let r = WHEEL_R;
        for i in 0..NT { let mut p = tp[i] + self.tail[i].dir * self.tail[i].len;
            if rests { let mut a = inv.transform_point3(p); let k = sstep(0.24, 0.16, a.x.abs()); if k > 0.0 { let ry = a.y + r; let rr = ry.hypot(a.z); let mn = r + 0.022; if rr < mn && rr > 0.05 { let f = lerp(1.0, mn / rr, k); a.y = ry * f - r; a.z *= f; p = at.transform_point3(a) } } } tp[i + 1] = p }
        let wqi = wq.inverse(); for i in 0..NT { let b = self.tail[i].bone; let pq = self.q[self.rig.parent[b].expect("tail hangs from the pelvis")]; if i > 0 { self.place(b) } let to = unit(wqi * (tp[i + 1] - tp[i])); self.q[b] = between(pq * self.tail[i].rest, to) * pq }
    }

    /// Skinning transform of every bone, in mouse space.
    pub fn bones(&self) -> Vec<DAffine3> {
        let mut pos = self.x.clone(); let mut done = vec![false; pos.len()];
        fn solve(i: usize, a: &Animator, pos: &mut [DVec3], done: &mut [bool]) { if done[i] { return } if let Some(p) = a.rig.parent[i] { solve(p, a, pos, done); pos[i] = a.q[p] * a.off[i] + pos[p] } done[i] = true }
        for i in 0..pos.len() { solve(i, self, &mut pos, &mut done) }
        (0..pos.len()).map(|i| DAffine3::from_rotation_translation(self.q[i], pos[i]) * DAffine3::from_translation(-self.rig.rest[i])).collect()
    }
}
