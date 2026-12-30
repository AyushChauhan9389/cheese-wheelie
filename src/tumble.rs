//! Wipe-outs: the wheel and the mouse become free rigid bodies and tumble over the real deck shapes. Ported from js/tumble.js.
use cheese_core::{level::*, physics::{Crash, Ride, sign}}; use glam::{DAffine3, DQuat, DVec3}; use rapier3d::prelude::*;
const MH: f64 = 0.42; // the mouse's centre above its feet
fn v(p: DVec3) -> Vector { Vector::new(p.x as f32, p.y as f32, p.z as f32) }
fn pose(p: DVec3, q: DQuat) -> Pose { let q = q.as_quat(); Pose::from_parts(v(p), Rotation::from_xyzw(q.x, q.y, q.z, q.w)) }
fn world(b: &RigidBody) -> DAffine3 { let (t, q) = (b.translation(), b.rotation()); DAffine3::from_rotation_translation(DQuat::from_xyzw(q.x as f64, q.y as f64, q.z as f64, q.w as f64).normalize(), DVec3::new(t.x as f64, t.y as f64, t.z as f64)) }
pub struct Tumble { bodies: RigidBodySet, colliders: ColliderSet, pipeline: PhysicsPipeline, params: IntegrationParameters, islands: IslandManager, broad: BroadPhaseBvh, narrow: NarrowPhase, joints: ImpulseJointSet, multi: MultibodyJointSet, soft: SoftBodySet, ccd: CCDSolver, live: Option<(RigidBodyHandle, RigidBodyHandle)>, acc: f64, /// sliding and falling decks: surface, collider, resting place
    moving: Vec<(usize, ColliderHandle, Vector)>, /// turning beams, by sweeper
    beams: Vec<ColliderHandle>, /// weights and paws, then both halves of each fence
    slams: Vec<ColliderHandle>, fences: Vec<[ColliderHandle; 2]>, stones: Vec<ColliderHandle> }
pub struct Moved { pub wheel: DAffine3, /// origin between the feet
    pub mouse: DAffine3, pub centre: DVec3, /// hardest knock the wheel took this frame
    pub hit: f64 }
impl Tumble {
    pub fn new(level: &Level) -> Self {
        let mut colliders = ColliderSet::new(); let mut moving = vec![]; let mut add = |shape: ColliderBuilder, p: DVec3, q: DQuat, f: f32, e: f32| { colliders.insert(shape.position(pose(p, q)).friction(f).restitution(e)) }; let cuboid = |x: f64, y: f64, z: f64| ColliderBuilder::cuboid(x as f32, y as f32, z as f32);
        for (i, s) in level.surfaces.iter().enumerate() {
            let (f, e) = if s.mat == Mat::Metal { (0.5, 0.25) } else { (0.8, 0.15) };
            match s.kind {
                Kind::Arc { radius, h0, turn, top, rise } => { let n = 14; let sg = turn.signum(); let l = turn.abs() * (radius + s.width / 2.0) / n as f64; for i in 0..n { let k = (i as f64 + 0.5) / n as f64; let h = h0 + turn * k; let top = top + rise * k; add(cuboid(s.width / 2.0, s.thick / 2.0, l / 2.0), DVec3::new(s.x - h.cos() * sg * radius, top - s.thick / 2.0, s.z - h.sin() * sg * radius), DQuat::from_rotation_y(-h), 0.5, 0.25); } }
                Kind::Box { length, heading, top } => { let p = DVec3::new(s.x, top - s.thick / 2.0, s.z); let c = add(cuboid(s.width / 2.0, s.thick / 2.0, length / 2.0), p, DQuat::from_rotation_y(-heading), f, e); if matches!(s.motion, Motion::Slide { .. } | Motion::Lift { .. } | Motion::Crumble { .. } | Motion::Flip { .. }) { moving.push((i, c, v(p))) } }
                Kind::Ramp { length, heading, y0, y1 } => { let p = ((y1 - y0) / length).atan(); add(cuboid(s.width / 2.0, s.thick / 2.0, length / 2.0 / p.cos()), DVec3::new(s.x, (y0 + y1) / 2.0 - s.thick / 2.0, s.z), DQuat::from_rotation_y(-heading) * DQuat::from_rotation_x(p), f, e); }
            }
        }
        for s in &level.turntables { add(ColliderBuilder::cylinder(TURNTABLE_THICK as f32 / 2.0, s.radius as f32), DVec3::new(s.x, s.top - TURNTABLE_THICK / 2.0, s.z), DQuat::IDENTITY, 0.8, 0.15); }
        for o in &level.posts { add(ColliderBuilder::cylinder(o.h as f32 / 2.0, o.r as f32), DVec3::from(o.pos), DQuat::IDENTITY, 0.8, 0.15); }
        for b in level.blocks.iter().chain(&level.solids) { let tilt = b.rise.atan(); let up = DVec3::Y * (b.h / 2.0); add(cuboid(b.across, b.h / 2.0, b.along / tilt.cos()), DVec3::new(b.x, b.base, b.z) + up, DQuat::from_rotation_y(-b.heading) * DQuat::from_rotation_x(tilt), 0.6, 0.3); }
        for b in &level.bumpers { add(ColliderBuilder::cylinder(BUMPER_H as f32 / 2.0, BUMPER_R as f32), DVec3::new(b.x, b.top + BUMPER_H / 2.0, b.z), DQuat::IDENTITY, 0.5, 0.8); }
        let beams = level.sweepers.iter().map(|q| add(cuboid(q.length / 2.0, SWEEP_R, SWEEP_R), DVec3::new(q.x, q.top + SWEEP_H, q.z), DQuat::IDENTITY, 0.5, 0.3)).collect();
        let slams = level.presses.iter().map(|q| add(cuboid(q.across, 0.5, q.along), DVec3::new(q.x, q.top + PRESS_UP + 0.5, q.z), DQuat::from_rotation_y(-q.heading), 0.6, 0.1)).collect();
        let fences = level.gates.iter().map(|q| [0; 2].map(|_| add(cuboid(q.wide / 2.0, FENCE_H / 2.0, FENCE_THICK), DVec3::new(q.x, q.top - 60.0, q.z), DQuat::from_rotation_y(-q.heading), 0.6, 0.3))).collect();
        let stones = level.stones.iter().map(|q| add(ColliderBuilder::cylinder(STONE_H as f32 / 2.0, STONE_R as f32), DVec3::new(q.x, q.top + STONE_H / 2.0, q.z), DQuat::IDENTITY, 0.4, 0.4)).collect();
        Tumble { bodies: RigidBodySet::new(), colliders, pipeline: PhysicsPipeline::new(), params: IntegrationParameters { dt: 1.0 / 120.0, ..Default::default() }, islands: IslandManager::new(), broad: BroadPhaseBvh::new(), narrow: NarrowPhase::new(), joints: ImpulseJointSet::new(), multi: MultibodyJointSet::new(), soft: SoftBodySet::new(), ccd: CCDSolver::new(), live: None, acc: 0.0, moving, beams, slams, fences, stones }
    }
    pub fn start(&mut self, r: &Ride, wheel: DAffine3, mouse: DAffine3) {
        self.stop(); self.acc = 0.0; let f = DVec3::new(r.heading.sin(), 0.0, -r.heading.cos()); let rt = DVec3::new(-f.z, 0.0, f.x); let lean = [r.lean, r.lean_rate, 1.0].into_iter().find(|v| *v != 0.0).unwrap_or(1.0); let side = sign(lean);
        let group = |own: u32| InteractionGroups::new(Group::from_bits_truncate(own), Group::from_bits_truncate(1), InteractionTestMode::And); // they hit the course, not each other
        let (_, wq, wp) = wheel.to_scale_rotation_translation(); let (_, mq, mp) = mouse.to_scale_rotation_translation();
        let w = self.bodies.insert(RigidBodyBuilder::dynamic().pose(pose(wp, wq)).linvel(v(DVec3::new(r.wx, r.vy, r.wz))).angvel(v(rt * (-r.v / WHEEL_R) + f * r.lean_rate)).ccd_enabled(true).angular_damping(0.25));
        self.colliders.insert_with_parent(ColliderBuilder::round_cylinder(WHEEL_HW as f32 - 0.03, WHEEL_R as f32 - 0.03, 0.03).position(pose(DVec3::ZERO, DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2))).density(2.2).friction(0.75).restitution(0.22).collision_groups(group(2)), w, &mut self.bodies);
        let off = r.crash == Some(Crash::Fall); // flails down slowly enough to be seen
        let kick = 1.1 + (r.v.abs() * 0.3).min(2.0); let vel = DVec3::new(r.wx * 0.9, r.vy + 2.4, r.wz * 0.9) + rt * (side * kick); let spin = f * (side * 3.0) + DVec3::new(-rt.x * 2.5, side * -1.5, -rt.z * 2.5);
        let m = self.bodies.insert(RigidBodyBuilder::dynamic().pose(pose(mp + mq * DVec3::Y * MH, mq)).linvel(v(vel)).angvel(v(spin)).angular_damping(1.6).linear_damping(if off { 4.0 } else { 0.15 }).gravity_scale(if off { 0.3 } else { 1.0 }).ccd_enabled(true));
        self.colliders.insert_with_parent(ColliderBuilder::capsule_y(0.2, 0.2).density(0.8).friction(0.9).restitution(0.12).collision_groups(group(4)), m, &mut self.bodies); self.live = Some((w, m));
    }
    pub fn step(&mut self, dt: f64, r: &Ride) -> Option<Moved> {
        let (w, m) = self.live?;
        for &(i, c, p) in &self.moving { let s = &r.level.surfaces[i]; let [x, z] = s.offset(r.t); let gone = matches!(s.motion, Motion::Crumble { hold } if r.t > r.touched[i] + hold) || s.flip_age(r.t).is_some_and(|a| a < FLIP_TURN); self.colliders[c].set_translation(p + Vector::new(x as f32, if gone { -60.0 } else { s.rise(r.t) as f32 }, z as f32)) }
        for (q, c) in r.level.presses.iter().zip(&self.slams) { self.colliders[*c].set_translation(v(DVec3::new(q.x, q.top + q.gap(r.t) + 0.5, q.z))) }
        for (q, c) in r.level.stones.iter().zip(&self.stones) { let [x, z] = q.at(r.t); self.colliders[*c].set_translation(v(DVec3::new(x, q.top + STONE_H / 2.0, z))) }
        for (q, c) in r.level.gates.iter().zip(&self.fences) { for (c, e) in c.iter().zip([-1.0, 1.0]) { let side = q.slit(r.t) + e * (q.open + q.wide / 2.0); self.colliders[*c].set_translation(v(DVec3::new(q.x + q.heading.cos() * side, q.top + FENCE_H / 2.0, q.z + q.heading.sin() * side))) } }
        for (q, c) in r.level.sweepers.iter().zip(&self.beams) { let (s, co) = q.angle(r.t).sin_cos(); let l = q.length / 2.0; self.colliders[*c].set_position(pose(DVec3::new(q.x + co * l, q.top + SWEEP_H, q.z + s * l), DQuat::from_rotation_y(-q.angle(r.t)))) }
        self.acc = (self.acc + dt).min(0.1); let mut hit = 0f64;
        while self.acc >= 1.0 / 120.0 { let v0 = self.bodies[w].linvel(); self.pipeline.step(Vector::new(0.0, -15.0, 0.0), &self.params, &mut self.islands, &mut self.broad, &mut self.narrow, &mut self.bodies, &mut self.colliders, &mut self.joints, &mut self.multi, &mut self.soft, &mut self.ccd, &(), &());
            let d = self.bodies[w].linvel() - v0; hit = hit.max((d + Vector::new(0.0, 0.125, 0.0)).length() as f64); self.acc -= 1.0 / 120.0 }
        let mw = world(&self.bodies[m]); let up = mw.matrix3 * DVec3::Y; let mut feet = mw; feet.translation -= up * MH; Some(Moved { wheel: world(&self.bodies[w]), mouse: feet, centre: mw.translation, hit })
    }
    pub fn stop(&mut self) { if let Some((w, m)) = self.live.take() { for b in [w, m] { self.bodies.remove(b, &mut self.islands, &mut self.colliders, &mut self.joints, &mut self.multi, &mut self.soft, true); } } }
}

#[cfg(test)] mod tests { use super::*; use cheese_core::stock::{self, STOCK};
    /// Wipes out in the middle of the first deck of this kind and says how far below its top the wheel ends up, and how far to the side.
    fn wipe_out(id: &str, after: f64) -> (f64, f64) {
        let level = STOCK.iter().map(|m| stock::level(m.code.as_ref())).find(|l| l.surfaces.iter().any(|s| s.id == id)).expect("a stock map has one"); let i = level.surfaces.iter().position(|s| s.id == id).unwrap(); let s = level.surfaces[i]; let Kind::Box { top, heading, .. } = s.kind else { panic!("{id} is a box") };
        let mut r = Ride::new(level.clone()); r.t = 10.0; r.touched[i] = 10.0 - after; let at = s.offset(r.t); r.reset(Spot { x: s.x + at[0], y: top, z: s.z + at[1], heading }); r.touched[i] = 10.0 - after; let mut t = Tumble::new(&level);
        let up = |h: f64| DAffine3::from_rotation_translation(DQuat::from_rotation_y(-heading), DVec3::new(r.x, r.y + h, r.z)); t.start(&r, up(WHEEL_R), up(WHEEL_R * 2.0)); let mut end = DVec3::ZERO; for _ in 0..120 { r.t += 1.0 / 120.0; end = t.step(1.0 / 120.0, &r).unwrap().wheel.translation }
        let o = s.offset(r.t); (top - end.y, (end.x - s.x - o[0]).hypot(end.z - s.z - o[1]))
    }
    #[test] fn a_sliding_deck_holds_the_wheel() { let (drop, _) = wipe_out("slider", 0.0); assert!(drop < 0.1, "fell {drop}") }
    #[test] fn a_deck_that_gave_way_does_not() { let (drop, _) = wipe_out("cracked", 5.0); assert!(drop > 3.0, "only fell {drop}"); let (drop, _) = wipe_out("cracked", -1000.0); assert!(drop < 0.1, "fell {drop} through a whole deck") }
    /// Throws the wheel at something on an open deck and says how far along it got.
    fn throw(put: impl Fn(&mut Level)) -> f64 {
        let mut l = Level { surfaces: vec![Surface { id: "test", motion: Motion::Still, style: Style::Boards, rail: Rail::None, mat: Mat::Wood, x: 0.0, z: -20.0, width: 8.0, thick: 0.5, kind: Kind::Box { length: 44.0, heading: 0.0, top: 0.0 } }], checkpoints: vec![Spot::default()], ..Default::default() }; put(&mut l); let level = std::sync::Arc::new(l);
        let mut r = Ride::new(level.clone()); r.v = 6.0; r.wz = -6.0; let mut t = Tumble::new(&level); t.start(&r, DAffine3::from_translation(DVec3::Y * WHEEL_R), DAffine3::from_translation(DVec3::Y * WHEEL_R * 2.0)); let mut end = 0.0; for _ in 0..150 { r.t += 1.0 / 120.0; end = t.step(1.0 / 120.0, &r).unwrap().wheel.translation.z } -end
    }
    #[test] fn nothing_solid_is_tumbled_through() {
        let block = |wall: f64| Block { x: 0.0, z: -3.0, heading: 0.0, along: 0.5, across: 1.5, base: 0.0, rise: 0.0, h: 0.95, wall }; let free = throw(|_| {}); assert!(free > 5.0, "only rolled {free}");
        for (name, far) in [("block", throw(|l| l.blocks.push(block(0.0)))), ("wall", throw(|l| l.blocks.push(block(1.0)))), ("fan", throw(|l| l.solids.push(block(0.0)))), ("bumper", throw(|l| l.bumpers.push(Bumper { x: 0.0, z: -3.0, top: 0.0 }))), ("beam", throw(|l| l.sweepers.push(Sweeper { x: -2.0, z: -3.0, top: 0.0, length: 4.0, omega: 0.0, phase: 0.0 })))] { assert!(far < 3.0, "went through a {name}, to {far:.1}") }
    }
}
