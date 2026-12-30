//! Draws the game with wgpu: sun shadow, ray-marched clouds, the scene in HDR, depth of field, bloom and the final grade.
mod gpu; pub mod needs; mod sky;
pub use gpu::Profiler;
use cheese_core::{decks, fur, gadgets, geo::{Geo, Lathe, Rng}, level::*, model::Model, props}; use glam::{DVec3, Mat3, Mat4, Vec3, Vec4}; use gpu::*; use std::{collections::HashMap, path::Path, sync::Arc}; use wgpu::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tier { #[default] High, Medium, Low }
struct Settings { hairs: usize, hair_w: f32, shadow: u32, cloud: (u32, u32, f64, f64), dof: bool, bloom: bool, aniso: bool, glow: bool, deck_tex: f32, deck_aniso: u16, sky_w: u32 }
impl Tier {
    /// Half-width of the area around the wheel that receives shadows.
    pub fn shadow_span(self) -> f64 { if self == Tier::Low { 5.5 } else { 7.5 } }
    pub fn shadow_size(self) -> u32 { self.settings().shadow }
    fn settings(self) -> Settings { match self {
        Tier::High => Settings { hairs: 150000, hair_w: 0.9, shadow: 2048, cloud: (960, 540, 48.0, 0.016), dof: true, bloom: true, aniso: true, glow: true, deck_tex: 1.0, deck_aniso: 12, sky_w: 0 },
        Tier::Medium => Settings { hairs: 62000, hair_w: 1.4, shadow: 1536, cloud: (576, 324, 34.0, 0.022), dof: false, bloom: true, aniso: false, glow: true, deck_tex: 0.75, deck_aniso: 12, sky_w: 6144 },
        Tier::Low => Settings { hairs: 20000, hair_w: 2.4, shadow: 1024, cloud: (320, 320, 26.0, 0.042), dof: false, bloom: false, aniso: false, glow: false, deck_tex: 0.5, deck_aniso: 4, sky_w: 4096 } } }
}
/// Everything that changes from frame to frame.
#[derive(Clone, Debug, Default)]
pub struct Frame { pub time: f32, /// camera to world
    pub camera: Mat4, pub fov: f32, pub sun: Vec3, pub sun_target: Vec3, pub mouse: Mat4, pub wheel: Mat4, pub bones: Vec<Mat4>, pub breath: f32, pub blink: f32, pub whisk: f32, pub whisk_fwd: f32, pub drag: Vec3, pub focus: f32, pub focus_range: f32, pub bokeh: f32, /// placement and strength
    pub crumbs: Vec<(Mat4, f32)>, pub dust: Vec<(Mat4, f32)>, pub sparks: Vec<(Mat4, f32)>, /// seconds since each deck was first ridden on; negative for never
    pub touched: Vec<f32>, /// the same for each mousetrap
    pub sprung: Vec<f32> }

#[repr(C)] #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals { view_proj: Mat4, view: Mat4, cam_world: Mat4, light_vp: Mat4, cam: Vec4, cam_local: Vec4, sun_dir: Vec4, sun_col: Vec4, cloud_r: Vec4, cloud_u: Vec4, cloud_f: Vec4, wind: Vec4, screen: Vec4, life: Vec4, drag: Vec4, flags: Vec4, sky_low: Vec4, sky_high: Vec4, env_tint: Vec4, sun_tint: Vec4 }
/// Colours that turn the one photographed sky into other times of day: near the horizon, overhead, light from the sky, light from the sun, lamp glow, saturation.
struct Air { low: Vec3, high: Vec3, env: Vec3, sun: Vec3, glow: f32, colour: f32 }
fn air(m: Mood) -> Air { let v = Vec3::new; match m {
    Mood::Day => Air { low: Vec3::ONE, high: Vec3::ONE, env: Vec3::ONE, sun: Vec3::ONE, glow: 1.0, colour: 0.0 },
    Mood::Dawn => Air { low: v(1.12, 0.80, 0.84), high: v(0.74, 0.70, 0.98), env: v(0.94, 0.82, 0.96), sun: v(0.92, 0.70, 0.66), glow: 1.6, colour: 0.05 },
    Mood::Sunset => Air { low: v(1.22, 0.68, 0.40), high: v(0.58, 0.44, 0.72), env: v(0.92, 0.70, 0.70), sun: v(1.05, 0.62, 0.36), glow: 2.2, colour: 0.10 },
    Mood::Overcast => Air { low: v(0.74, 0.76, 0.76), high: v(0.72, 0.66, 0.58), env: v(0.98, 0.92, 0.84), sun: v(0.26, 0.29, 0.34), glow: 1.5, colour: -0.42 },
    Mood::Night => Air { low: v(0.17, 0.24, 0.46), high: v(0.05, 0.08, 0.20), env: v(0.30, 0.40, 0.72), sun: v(0.17, 0.27, 0.52), glow: 4.0, colour: 0.0 },
} }
#[repr(C)] #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Object { model: Mat4, normal: [Vec4; 3], extra: Vec4 }
fn object(m: Mat4, extra: f32) -> Object { let n = Mat3::from_mat4(m).inverse().transpose(); Object { model: m, normal: [n.x_axis, n.y_axis, n.z_axis].map(|c| c.extend(0.0)), extra: Vec4::new(extra, 0.0, 0.0, 0.0) } }
#[repr(C)] #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex { pos: [f32; 3], nor: [f32; 3], uv: [f32; 2], tint: [f32; 4], aux: [f32; 2] }
#[repr(C)] #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SkinVertex { pos: [f32; 3], nor: [f32; 3], uv: [f32; 2], len_ao: [f32; 2], joints: [u8; 4], weights: [f32; 4] }

/// What a mesh is attached to.
#[derive(Clone, Copy)]
enum Node { World, Fixed(Mat4), Wheel, Mouse, Disc(usize), Gantry(usize), Swing(usize), Log(usize), /// a deck that slides or falls
    Moving(usize), /// the running top of a conveyor
    Belt(usize), Sweeper(usize), Fan(usize), Blades(usize), Balloon(usize), Carriage(usize), Gun(usize), Blob(usize), Puddle(usize), Stone(usize), /// a big gun above a slope, and one of the balls it has sent rolling
    Big(usize), Ball(usize, usize), /// the ground below a big gun's muzzle, turning with the gun, and the ball waiting in the barrel
    Turret(usize), Load(usize), /// the bar of a mousetrap, the falling part of a press or paw, half a fence, a lift
    Bar(usize), Slam(usize), Fence(usize, bool), Lift(usize) }
/// Where copies of a mesh stand. All but the first depend on the course.
enum Where { At(Vec<Node>), Lanterns, Logs(fn(usize) -> Node), Finish(Vec<Mat4>) }
/// The drawing order, which stays the same for every course.
enum Part { One(usize, usize, Look, Where), Decks, Discs, Gadgets }
/// The meshes of one course. Slow to make but needs no GPU, so it can be done on another thread.
pub struct Course { level: Arc<Level>, decks: Vec<(decks::Skin, Verts, Node)>, gadgets: Vec<(decks::Skin, Verts, Vec<Node>)>, discs: Vec<[(props::Skin, Verts); 2]>, lanterns: Vec<Node> }
type Verts = (Vec<Vertex>, Vec<u32>);
impl Course {
    pub fn new(level: Arc<Level>) -> Self {
        let built = decks::build(&level); let discs = props::discs(&level).into_iter().map(|t| t.map(|(k, g)| (k, (verts(&g), g.idx)))).collect();
        let moves = |i: usize| matches!(level.surfaces[i].motion, Motion::Slide { .. } | Motion::Lift { .. } | Motion::Crumble { .. } | Motion::Flip { .. }); let mut gadgets = vec![]; let mut add = |parts: Vec<(decks::Skin, Geo)>, at: Vec<Node>| if !at.is_empty() { for (k, g) in parts { gadgets.push((k, (verts(&g), g.idx), at.clone())) } };
        add(gadgets::barrel(), level.posts.iter().filter(|p| p.barrel).map(|p| Node::Fixed(heading(p.pos[0], p.pos[1] - p.h / 2.0, p.pos[2], p.pos[0] * 7.0))).collect());
        for (i, s) in level.surfaces.iter().enumerate() { if let (Motion::Belt { speed }, Kind::Box { length, .. }) = (s.motion, s.kind) { add(gadgets::belt(s.width - 0.36, length, speed > 0.0), vec![Node::Belt(i)]) } }
        for (i, s) in level.surfaces.iter().enumerate() { let Kind::Box { length, heading: h, top } = s.kind else { continue }; let near = heading(s.x - h.sin() * length / 2.0, top, s.z + h.cos() * length / 2.0, h); match s.motion {
            Motion::Slip { cheese, .. } => add(gadgets::slab(s.width, length, cheese, None), vec![Node::Fixed(near)]),
            Motion::Flip { .. } => { let m = near.as_dmat4(); add(gadgets::block(s.width, length, s.thick).into_iter().map(|(k, mut g)| { for p in &mut g.pos { *p = m.transform_point3(*p) } for n in &mut g.nor { *n = m.transform_vector3(*n) } (k, g) }).collect(), vec![Node::Moving(i)]) }
            _ => {}
        } }
        let guns = 0..level.cannons.len(); let [body, gun] = gadgets::cannon(); add(body, guns.clone().map(Node::Carriage).collect()); add(gun, guns.clone().map(Node::Gun).collect()); add(gadgets::blob(), guns.map(Node::Blob).collect());
        let tilt = |x: f64, y: f64, z: f64, h: f64, rise: f64| Node::Fixed(heading(x, y, z, h) * Mat4::from_rotation_x(rise.atan() as f32)); let paint = level.look.paint;
        add(gadgets::bumper(), level.bumpers.iter().map(|b| Node::Fixed(heading(b.x, b.top, b.z, b.x))).collect());
        for b in &level.blocks { add(gadgets::block_of(b.along, b.across, b.h, b.wall != 0.0, paint), vec![tilt(b.x, b.base, b.z, b.heading, b.rise)]) }
        add(gadgets::cannon()[1].iter().map(|(k, g)| (*k, g.clone())).collect(), (0..level.rollers.len()).map(Node::Big).collect()); add(gadgets::ball(), (0..level.rollers.len()).flat_map(|i| (0..VOLLEY).map(move |k| Node::Ball(i, k)).chain([Node::Load(i)])).collect());
        for (i, q) in level.rollers.iter().enumerate() { let [a, side, y] = q.muzzle; let (s, c) = q.heading.sin_cos(); add(gadgets::cradle(y), vec![Node::Turret(i)]); add(gadgets::stand(y, q.arch, paint), vec![Node::Fixed(heading(q.x + s * a + c * side, q.top, q.z - c * a + s * side, q.heading))]) }
        for (i, p) in level.puddles.iter().enumerate() { add(gadgets::puddle(p.r), vec![Node::Puddle(i)]) }
        for (i, q) in level.sweepers.iter().enumerate() { add(gadgets::sweeper(q.length), vec![Node::Sweeper(i)]) }
        let [body, blades] = gadgets::fan(); add(body, (0..level.fans.len()).map(Node::Fan).collect()); add(blades, (0..level.fans.len()).map(Node::Blades).collect());
        for s in &level.surfaces { if let (Motion::Slip { cheese, .. }, Kind::Arc { radius, h0, turn, top, .. }) = (s.motion, s.kind) { let q = turn.signum(); add(gadgets::slab(s.width, turn.abs() * radius, cheese, Some((q, radius))), vec![Node::Fixed(heading(s.x - h0.cos() * q * radius, top, s.z - h0.sin() * q * radius, h0))]) } }
        add(gadgets::stone(), (0..level.stones.len()).map(Node::Stone).collect());
        let [board, bar] = gadgets::mousetrap(); add(board, level.traps.iter().map(|q| Node::Fixed(heading(q.x, q.top, q.z, q.heading))).collect()); add(bar, (0..level.traps.len()).map(Node::Bar).collect());
        for (i, q) in level.presses.iter().enumerate() { if q.side != 0.0 { add(gadgets::paw(q.along, q.across), vec![Node::Slam(i)]); continue } let [weight, frame] = gadgets::press(q.along, q.across, paint); add(weight, vec![Node::Slam(i)]); add(frame, vec![Node::Fixed(heading(q.x, q.top, q.z, q.heading))]) }
        for (i, q) in level.gates.iter().enumerate() { add(gadgets::fence(q.wide + q.amp - q.open + 0.1, paint), vec![Node::Fence(i, false), Node::Fence(i, true)]) }
        for (i, s) in level.surfaces.iter().enumerate() { if let (Motion::Lift { .. }, Kind::Box { top, heading: h, .. }) = (s.motion, s.kind) { let [tube, rod] = gadgets::piston(paint, s.thick); add(tube, vec![Node::Fixed(heading(s.x, top, s.z, h))]); add(rod, vec![Node::Lift(i)]) } }
        for silk in 0..gadgets::SILK_COUNT { add(gadgets::balloon(silk), (0..level.balloons.len()).filter(|&i| level.balloons[i].silk == silk).map(Node::Balloon).collect()) }
        Course { decks: built.chunks.into_iter().map(|c| (c.skin, (verts(&c.geo), c.geo.idx), if moves(c.surface) { Node::Moving(c.surface) } else { Node::World })).collect(), gadgets, discs, lanterns: built.lanterns.iter().map(|m| Node::Fixed(m.as_mat4())).collect(), level }
    }
}
fn heading(x: f64, y: f64, z: f64, h: f64) -> Mat4 { Mat4::from_translation(Vec3::new(x as f32, y as f32, z as f32)) * Mat4::from_rotation_y(-h as f32) }
/// How deep in the barrel the next ball sits, from 1 down to almost out, during the last second before the shot.
fn loaded(age: f64, period: f64) -> Option<f32> { let k = ((age - period + 0.9) / 0.5).min(1.0); (k > 0.0).then(|| 1.0 - 0.85 * (k * k * (3.0 - 2.0 * k)) as f32) }
impl Node {
    fn matrix(self, l: &Level, f: &Frame) -> Mat4 { let pend = |i: usize| &l.pendulums[i]; match self {
        Node::World => Mat4::IDENTITY, Node::Fixed(m) => m, Node::Wheel => f.wheel, Node::Mouse => f.mouse,
        Node::Disc(i) => { let d = &l.turntables[i]; heading(d.x, d.top, d.z, -d.omega * f.time as f64) }
        Node::Gantry(i) => heading(pend(i).x, pend(i).pivot_y, pend(i).z, pend(i).heading),
        Node::Swing(i) => Node::Gantry(i).matrix(l, f) * Mat4::from_rotation_z(pend(i).angle(f.time as f64) as f32),
        Node::Moving(i) if let Some(age) = l.surfaces[i].flip_age(f.time as f64) => { let s = &l.surfaces[i]; let (Kind::Box { top, .. }, Motion::Flip { period, .. }) = (s.kind, s.motion) else { return Mat4::IDENTITY }; let mid = Vec3::new(s.x as f32, (top - s.thick / 2.0) as f32, s.z as f32);
            let k = (age / FLIP_TURN).min(1.0); let k = k * k * (3.0 - 2.0 * k); let warn = ((age - (period - FLIP_WARN)) / FLIP_WARN).max(0.0); let a = if k < 1.0 { k * std::f64::consts::PI } else { (f.time as f64 * 55.0).sin() * 0.045 * warn };
            Mat4::from_translation(mid) * Mat4::from_axis_angle(Vec3::new(s.heading().sin() as f32, 0.0, -s.heading().cos() as f32), a as f32) * Mat4::from_translation(-mid) }
        Node::Carriage(i) => { let q = &l.cannons[i]; heading(q.x, q.top, q.z, q.heading) }
        Node::Gun(i) => Node::Carriage(i).matrix(l, f) * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.34 * (-(l.cannons[i].age(f.time as f64)) * 5.0).exp() as f32)),
        Node::Turret(i) => { let q = &l.rollers[i]; let [a, side, _] = q.muzzle; let a = a - PIVOT; let (s, c) = q.heading.sin_cos(); heading(q.x + s * a + c * side, q.top, q.z - c * a + s * side, q.heading + q.aim(f.time as f64)) * Mat4::from_translation(Vec3::Z * -PIVOT as f32) }
        Node::Load(i) => { let q = &l.rollers[i]; let Some(back) = loaded(q.shot(f.time as f64, 0).0, q.period) else { return Mat4::from_translation(Vec3::Y * -900.0) }; Node::Turret(i).matrix(l, f) * Mat4::from_translation(Vec3::new(0.0, (q.muzzle[2] - back as f64 * 0.1) as f32, back * 1.1)) }
        Node::Big(i) => { let q = &l.rollers[i]; let y = q.muzzle[2]; let kick = 0.55 * (-q.shot(f.time as f64, 0).0 * 4.5).exp(); Node::Turret(i).matrix(l, f) * Mat4::from_translation(Vec3::Y * y as f32) * Mat4::from_rotation_x(-0.10) * Mat4::from_scale(Vec3::splat(1.85)) * Mat4::from_translation(Vec3::new(0.0, -MUZZLE as f32, kick as f32)) }
        Node::Ball(i, k) => { let q = &l.rollers[i]; let Some(([x, y, z], d)) = q.ball(l, f.time as f64, k) else { return Mat4::from_translation(Vec3::Y * -900.0) }; heading(x, y, z, q.heading) * Mat4::from_rotation_x(-(d / BALL_R) as f32) }
        Node::Blob(i) => { let q = &l.cannons[i]; let Some([x, y, z]) = q.blob(f.time as f64) else { return loaded(q.age(f.time as f64), q.period).map_or(Mat4::from_translation(Vec3::Y * -900.0), |b| Node::Gun(i).matrix(l, f) * Mat4::from_translation(Vec3::new(0.0, MUZZLE as f32 - b * 0.06, b * 0.6)) * Mat4::from_scale(Vec3::splat(0.84))) }; let wob = (f.time * 26.0).sin() * 0.10; heading(x, y, z, q.heading) * Mat4::from_rotation_x(-f.time * 5.0) * Mat4::from_scale(Vec3::new(1.0 - wob, 1.0 + wob, 1.12)) }
        Node::Puddle(i) => { let p = &l.puddles[i]; let hit = l.cannons.get(i).map_or(9.0, |q| q.age(f.time as f64) - q.reach / q.speed); let k = if hit > 0.0 { 1.0 + 0.16 * ((-hit * 4.0).exp() * (hit * 22.0).cos()) as f32 } else { 1.0 }; heading(p.x, p.top, p.z, p.x * 3.0) * Mat4::from_scale(Vec3::new(k, 1.0, k)) }
        Node::Moving(i) => { let s = &l.surfaces[i]; let [x, z] = s.offset(f.time as f64); let Motion::Crumble { hold } = s.motion else { return Mat4::from_translation(Vec3::new(x as f32, s.rise(f.time as f64) as f32, z as f32)) };
            let t = f.touched.get(i).copied().unwrap_or(-1.0); if t < 0.0 { return Mat4::IDENTITY } let hold = hold as f32; let shake = (t / hold).min(1.0) * 0.022; let fall = (t - hold).max(0.0); let mid = Vec3::new(s.x as f32, 0.0, s.z as f32); let tilt = fall * if i % 2 == 0 { 0.7 } else { -0.55 };
            Mat4::from_translation(mid + Vec3::new((t * 71.0).sin() * shake, (t * 53.0).sin() * shake - 7.5 * fall * fall, (t * 61.0).sin() * shake)) * Mat4::from_rotation_z(tilt) * Mat4::from_rotation_x(tilt * 0.6) * Mat4::from_translation(-mid) }
        Node::Belt(i) => { let s = &l.surfaces[i]; let Kind::Box { length, heading: h, top } = s.kind else { return Mat4::IDENTITY }; heading(s.x - h.sin() * length / 2.0, top, s.z + h.cos() * length / 2.0, h) }
        Node::Stone(i) => { let q = &l.stones[i]; let [x, z] = q.at(f.time as f64); heading(x, q.top, z, q.heading + (f.time as f64 * 0.5 + q.phase).sin() * 1.2) }
        Node::Bar(i) => { let q = &l.traps[i]; let t = f.sprung.get(i).copied().unwrap_or(-1.0) as f64; let half = std::f64::consts::PI; let a = if !(0.0..TRAP_SHUT).contains(&t) { 0.02 } else if t < TRAP_WAIT { 0.04 + (t * 80.0).sin() * 0.03 } else { ((t - TRAP_WAIT) / 0.07).min(1.0) * ((TRAP_SHUT - t) / 0.5).min(1.0) * (half - 0.04) + 0.02 }; heading(q.x, q.top + gadgets::TRAP_HINGE, q.z, q.heading) * Mat4::from_rotation_x(-a as f32) }
        Node::Slam(i) => { let q = &l.presses[i]; heading(q.x, q.top + q.gap(f.time as f64), q.z, q.heading + if q.side < 0.0 { std::f64::consts::PI } else { 0.0 }) }
        Node::Fence(i, right) => { let q = &l.gates[i]; let side = q.slit(f.time as f64) + if right { q.open } else { -q.open }; heading(q.x + q.heading.cos() * side, q.top, q.z + q.heading.sin() * side, q.heading + if right { std::f64::consts::PI } else { 0.0 }) }
        Node::Lift(i) => { let s = &l.surfaces[i]; let Kind::Box { top, heading: h, .. } = s.kind else { return Mat4::IDENTITY }; heading(s.x, top + s.rise(f.time as f64), s.z, h) }
        Node::Sweeper(i) => { let q = &l.sweepers[i]; heading(q.x, q.top, q.z, q.angle(f.time as f64)) }
        Node::Fan(i) => { let q = &l.fans[i]; heading(q.x - q.heading.sin() * q.back, q.top, q.z + q.heading.cos() * q.back, q.heading) }
        Node::Blades(i) => Node::Fan(i).matrix(l, f) * Mat4::from_translation(Vec3::Y * gadgets::FAN_Y as f32) * Mat4::from_rotation_z(f.time * 11.0),
        Node::Balloon(i) => { let b = &l.balloons[i]; let k = f.time as f64; let p = b.turn; heading(b.at[0] + (k * 0.11 + p).sin() * 0.8, b.at[1] + (k * 0.23 + p).sin() * 0.5, b.at[2] + (k * 0.09 + p).cos() * 0.8, p + (k * 0.05).sin() * 0.4) }
        Node::Log(i) => Node::Swing(i).matrix(l, f) * Mat4::from_translation(Vec3::new(0.0, -pend(i).length as f32, 0.0)),
    } }
    /// One number for the shader: how far a conveyor has run.
    fn extra(self, l: &Level, f: &Frame) -> f32 { match self { Node::Belt(i) => if let Motion::Belt { speed } = l.surfaces[i].motion { (speed * f.time as f64).rem_euclid(1.5) as f32 } else { 0.0 }, _ => 0.0 } }
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)] enum Blend { Opaque, Alpha, Add }
/// `reach`: how far shader animation may carry vertices beyond the mesh's own bounds.
struct Item { reach: f32, mesh: usize, pipe: RenderPipeline, shadow: Option<RenderPipeline>, material: usize, first: u32, count: u32 }
/// Room for the busiest course: its deck meshes, lanterns, logs and discs, and the particles.
const MAX_NODES: usize = 1024;
const CRUMBS: usize = 72; const DUST: usize = 40; const SPARKS: usize = 80; const SAMPLES: u32 = 4; const DEPTH: TextureFormat = TextureFormat::Depth32Float; const NEAR: f32 = 0.08; const FAR: f32 = 900.0;

/// Render targets that follow the window size.
struct Targets { w: u32, h: u32, msaa: TextureView, depth: TextureView, color: TextureView, dof: Option<Dof>, bloom: Option<Bloom>, grade: Draw }
struct Dof { near: TextureView, far: TextureView, soft: [TextureView; 2], half: TextureView, blur: TextureView, fills: [TextureView; 2], out: TextureView, coc: Draw, soften: [Draw; 2], shrink: Draw, blurs: [Draw; 2], fill: Draw, mix: Draw }
struct Bloom { bright: TextureView, h: Vec<TextureView>, v: Vec<TextureView>, out: TextureView, pick: Draw, blurs: Vec<[Draw; 2]>, adds: Vec<Draw> }

/// The wheels to choose from: folder name, and what players see. The first is the original one.
pub const WHEELS: [(&str, &str); 7] = [("classic", "Classic"), ("emmental", "Swiss"), ("gruyere", "Gruyere"), ("wax", "Red Wax"), ("donut", "Donut"), ("pizza", "Pizza"), ("machine", "Brass Gears")];
/// A wheel's shape and pictures, decoded but not on the graphics card yet.
pub struct Wheel { shape: Verts, pictures: [image::RgbaImage; 3], look: Look }
impl Wheel {
    /// The picture on a wheel's card.
    pub fn card(assets: &Path, i: usize) -> image::RgbaImage { let n = format!("skins/{}_card.webp", WHEELS[i].0); decode(&read(&assets.join(&n)), &n) }
    pub fn load(assets: &Path, i: usize) -> Self {
        let name = WHEELS[i].0; let at = if i == 0 { "props/wheel".into() } else { format!("skins/{name}") }; let get = |end: &str| { let n = format!("{at}{end}"); (read(&assets.join(&n)), n) };
        let pictures = std::thread::scope(|t| ["_albedo.webp", "_orm.webp", "_normal.webp"].map(|e| t.spawn(move || { let (b, n) = get(e); decode(&b, &n) })).map(|h| h.join().expect("image decoding"))); Wheel { shape: model_mesh(&Model::parse(&get(".gltf.json").0), 0, 1.0), pictures, look: look(match name { "classic" => "fs_cheese", "machine" => "fs_wheel", _ => "fs_treat" }) }
    }
}
/// Where the wheel is kept among the meshes, materials and parts, and what a new one needs.
struct Hub { mesh: usize, material: usize, part: usize, layout: BindGroupLayout, sampler: Sampler }
pub struct Renderer { hub: Hub, tier: Tier, s: Settings, post: Post, level: Arc<Level>, parts: Vec<Part>, looks: Looks, shades: Shades, /// how many meshes belong to every course
    shared: usize, meshes: Vec<Mesh>, items: Vec<Item>, nodes: Vec<Node>, materials: Vec<BindGroup>, globals: Buffer, objects: Buffer, bones: Buffer, scene_group: BindGroup, shadow_group: BindGroup, shadow: TextureView, cloud: TextureView, cloud_pipe: RenderPipeline, cloud_group: BindGroup, sky_pipe: RenderPipeline, pipes: PostPipes, t: Option<Targets>, linear_out: bool, pub profiler: Option<Profiler>, drawn: Option<(u32, u32)> }
struct PostPipes { coc: RenderPipeline, soften: RenderPipeline, copy: RenderPipeline, blur: RenderPipeline, fill: RenderPipeline, mix: RenderPipeline, bright: RenderPipeline, bloom: [RenderPipeline; 5], add: RenderPipeline, grade: RenderPipeline }

fn verts(g: &Geo) -> Vec<Vertex> { (0..g.pos.len()).map(|i| Vertex { pos: g.pos[i].as_vec3().to_array(), nor: g.nor[i].as_vec3().to_array(), uv: g.uv[i], tint: g.tint_ao[i], aux: g.wear_paint[i] }).collect() }
fn plain(pos: &[[f32; 3]], nor: &[[f32; 3]], uv: &[[f32; 2]], aux: &[[f32; 2]]) -> Vec<Vertex> { (0..pos.len()).map(|i| Vertex { pos: pos[i], nor: nor[i], uv: uv[i], tint: [1.0; 4], aux: aux.get(i).copied().unwrap_or_default() }).collect() }
fn model_mesh(m: &Model, mesh: usize, uv: f64) -> (Vec<Vertex>, Vec<u32>) {
    let p = m.primitive(mesh, 0); let s = m.json["nodes"].as_array().unwrap().iter().find(|n| n["mesh"].as_u64() == Some(mesh as u64)).and_then(|n| n["scale"][0].as_f64()).unwrap_or(1.0);
    let v3 = |n: &str, k: f64| p.attr(n).chunks_exact(3).map(|c| [c[0] * k, c[1] * k, c[2] * k].map(|v| v as f32)).collect::<Vec<_>>(); let t: Vec<_> = p.attr("TEXCOORD_0").chunks_exact(2).map(|c| [(c[0] * uv) as f32, (c[1] * uv) as f32]).collect(); (plain(&v3("POSITION", s), &v3("NORMAL", 1.0), &t, &[]), p.index())
}
/// Broken, pitted lumps: a twice-split icosahedron with every corner pushed in or out.
fn crumb() -> (Vec<Vertex>, Vec<u32>) {
    let t = (1.0 + 5f64.sqrt()) / 2.0; let c = [[-1.0, t, 0.0], [1.0, t, 0.0], [-1.0, -t, 0.0], [1.0, -t, 0.0], [0.0, -1.0, t], [0.0, 1.0, t], [0.0, -1.0, -t], [0.0, 1.0, -t], [t, 0.0, -1.0], [t, 0.0, 1.0], [-t, 0.0, -1.0], [-t, 0.0, 1.0]].map(DVec3::from);
    let faces = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
    let mut r = Rng::new(9); let mut seen: Vec<([i64; 3], f64)> = vec![]; let mut out = vec![];
    for f in faces { let at = |i: usize, j: usize| (c[f[0]] * (3 - i - j) as f64 + c[f[1]] * i as f64 + c[f[2]] * j as f64).normalize(); let mut tris = vec![]; for i in 0..3 { for j in 0..3 - i { tris.push([at(i, j), at(i + 1, j), at(i, j + 1)]); if i + j < 2 { tris.push([at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]) } } }
        for t in tris { let p = t.map(|p| { let key = (p * 1000.0).round().to_array().map(|v| v as i64); let s = match seen.iter().find(|e| e.0 == key) { Some(e) => e.1, None => { let s = 0.62 + 0.55 * r.next(); seen.push((key, s)); s } }; p * s * DVec3::new(1.0, 0.72, 0.9) }); let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize().as_vec3().to_array();
            for p in p { out.push(Vertex { pos: p.as_vec3().to_array(), nor: n, uv: [(0.19 + p.x * 0.05) as f32, (0.22 + p.z * 0.07) as f32], tint: [1.0; 4], aux: [0.0; 2] }) } } }
    let n = out.len() as u32; (out, (0..n).collect())
}
fn cube() -> (Vec<Vertex>, Vec<u32>) { let mut v = vec![]; let mut i = vec![]; for a in 0..3 { for s in [-0.5f32, 0.5] { let b = v.len() as u32; for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] { let mut p = [0.0; 3]; p[a] = s; p[(a + 1) % 3] = x; p[(a + 2) % 3] = y; let mut n = [0.0; 3]; n[a] = s * 2.0; v.push(Vertex { pos: p, nor: n, uv: [0.0; 2], tint: [1.0; 4], aux: [0.0; 2] }) } i.extend(if s > 0.0 { [b, b + 1, b + 2, b, b + 2, b + 3] } else { [b, b + 2, b + 1, b, b + 3, b + 2] }) } } (v, i) }

/// The six sides of what a view-projection matrix can see, pointing inwards.
fn planes(m: &Mat4) -> [Vec4; 6] { let r = m.transpose(); [r.w_axis + r.x_axis, r.w_axis - r.x_axis, r.w_axis + r.y_axis, r.w_axis - r.y_axis, r.z_axis, r.w_axis - r.z_axis].map(|p| p / p.truncate().length().max(1e-6)) }

struct Builder<'a> { d: &'a Device, q: &'a Queue, post: &'a Post, mat_layout: BindGroupLayout, blank: TextureView, meshes: Vec<Mesh>, parts: Vec<Part>, materials: Vec<BindGroup> }
/// Pipelines, made once per way of shading.
struct Looks { module: ShaderModule, layout: PipelineLayout, shadow_layout: PipelineLayout, head: f64, made: HashMap<Look, (RenderPipeline, Option<RenderPipeline>)> }
/// Materials used by course-specific meshes.
#[derive(Clone, Copy)] struct Shades { deck_wood: usize, deck_steel: usize, deck_rope: usize, timber: usize, steels: usize, rope: usize, cloth: usize }
impl Shades {
    fn deck(&self, k: decks::Skin) -> (usize, Look) { match k { decks::Skin::Wood => (self.deck_wood, look("fs_wood")), decks::Skin::Paint => (self.deck_wood, look("fs_paint")), decks::Skin::Steel => (self.deck_steel, look("fs_deck_steel")), decks::Skin::Rope => (self.deck_rope, look("fs_rope")), decks::Skin::Cloth => (self.cloth, Look { two_sided: true, ..look("fs_silk") }), decks::Skin::Belt => (self.deck_steel, look("fs_belt")), decks::Skin::Goo => (self.deck_wood, look("fs_goo")), decks::Skin::Ice => (self.deck_wood, look("fs_ice")) } }
    fn prop(&self, k: props::Skin) -> (usize, Look) { match k { props::Skin::Wood => (self.timber, look("fs_timber")), props::Skin::Steel => (self.steels, look("fs_steel")), props::Skin::Chequer => (self.steels, Look { cheq: true, ..look("fs_steel") }), props::Skin::Satin => (self.steels, Look { satin: true, ..look("fs_steel") }), props::Skin::Rope => (self.rope, look("fs_gate_rope")) } }
}
/// How to shade a mesh: vertex and fragment entry points, then the exceptions.
#[derive(Clone, Copy, PartialEq, Eq, Hash)] struct Look { vs: &'static str, fs: &'static str, blend: Blend, two_sided: bool, shadow: bool, cheq: bool, satin: bool }
fn look(fs: &'static str) -> Look { Look { vs: "vs", fs, blend: Blend::Opaque, two_sided: false, shadow: true, cheq: false, satin: false } }
impl Looks {
    fn get(&mut self, d: &Device, l: Look) -> (RenderPipeline, Option<RenderPipeline>) {
        if let Some(p) = self.made.get(&l) { return p.clone() }
        let p = (self.pipeline(d, l, false), l.shadow.then(|| self.pipeline(d, l, true))); self.made.insert(l, p.clone()); p
    }
    fn pipeline(&self, d: &Device, l: Look, shadow: bool) -> RenderPipeline {
        use VertexFormat::*; const PLAIN: [VertexAttribute; 5] = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4, 4 => Float32x2]; const SKIN: [VertexAttribute; 6] = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x2, 4 => Uint8x4, 5 => Float32x4];
        const FUR: [VertexAttribute; 7] = vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Snorm16x4, 3 => Unorm8x4, 4 => Unorm8x4, 5 => Uint8x4, 6 => Unorm8x4]; const WHISKER: [VertexAttribute; 4] = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x4]; let _ = Float32;
        let (attributes, stride): (&[VertexAttribute], usize) = match l.vs { "vs_skin" | "vs_eye" => (&SKIN, size_of::<SkinVertex>()), "vs_fur" => (&FUR, size_of::<fur::FurVertex>()), "vs_whisker" => (&WHISKER, size_of::<fur::WhiskerVertex>()), _ => (&PLAIN, size_of::<Vertex>()) };
        let entry = if shadow { format!("{}_shadow", l.vs) } else { l.vs.into() }; let c: &[(&str, f64)] = &[("HEAD", self.head)]; let fc: &[(&str, f64)] = &[("CHEQ", l.cheq as u8 as f64), ("SATIN", l.satin as u8 as f64)]; let opt = |constants| PipelineCompilationOptions { constants, ..Default::default() };
        let blend = match l.blend { Blend::Opaque => None, Blend::Alpha => Some(BlendState::ALPHA_BLENDING), Blend::Add => Some(BlendState { color: BlendComponent { src_factor: BlendFactor::SrcAlpha, dst_factor: BlendFactor::One, operation: BlendOperation::Add }, alpha: BlendComponent::OVER }) };
        d.create_render_pipeline(&RenderPipelineDescriptor { label: Some(l.fs), layout: Some(if shadow { &self.shadow_layout } else { &self.layout }), vertex: VertexState { module: &self.module, entry_point: Some(&entry), compilation_options: opt(if l.vs == "vs_whisker" { c } else { &[] }), buffers: &[Some(VertexBufferLayout { array_stride: stride as u64, step_mode: VertexStepMode::Vertex, attributes })] },
            primitive: PrimitiveState { cull_mode: if l.two_sided { None } else if shadow { Some(Face::Front) } else { Some(Face::Back) }, ..Default::default() }, // casting from back faces avoids shadow acne
            depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(l.blend == Blend::Opaque), depth_compare: Some(CompareFunction::LessEqual), stencil: Default::default(), bias: Default::default() }), multisample: MultisampleState { count: if shadow { 1 } else { SAMPLES }, ..Default::default() },
            fragment: (!shadow).then_some(FragmentState { module: &self.module, entry_point: Some(l.fs), compilation_options: opt(if l.fs == "fs_steel" { fc } else { &[] }), targets: &[Some(ColorTargetState { format: HDR, blend, write_mask: ColorWrites::ALL })] }), multiview_mask: None, cache: None })
    }
}
impl Builder<'_> {
    fn material(&mut self, tex: &[&TextureView], samp: &Sampler) -> usize { let t = |i: usize| BindingResource::TextureView(tex.get(i).copied().unwrap_or(&self.blank)); self.materials.push(group(self.d, &self.mat_layout, &[t(0), t(1), t(2), BindingResource::Sampler(samp)])); self.materials.len() - 1 }
    fn mesh<T: bytemuck::Pod>(&mut self, (v, i): (Vec<T>, Vec<u32>)) -> usize { self.meshes.push(mesh(self.d, &v, &i)); self.meshes.len() - 1 }
    fn geo(&mut self, g: &Geo) -> usize { self.mesh((verts(g), g.idx.clone())) }
    fn part(&mut self, mesh: usize, material: usize, l: Look, at: Where) { self.parts.push(Part::One(mesh, material, l, at)) }
    fn item(&mut self, mesh: usize, material: usize, l: Look, nodes: &[Node]) { self.part(mesh, material, l, Where::At(nodes.to_vec())) }
    fn image(&self, img: &image::RgbaImage, srgb: bool) -> TextureView { image(self.d, self.q, self.post, img, srgb) }
}
fn read(p: &Path) -> Vec<u8> { std::fs::read(p).unwrap_or_else(|e| panic!("missing game file {}: {e}", p.display())) }
fn decode(b: &[u8], what: &str) -> image::RgbaImage { image::load_from_memory(b).unwrap_or_else(|e| panic!("damaged game file {what}: {e}")).to_rgba8() }

impl Renderer {
    /// `linear_out`: the output view converts to sRGB by itself.
    #[allow(clippy::too_many_arguments)]
    pub fn new(d: &Device, q: &Queue, assets: &Path, tier: Tier, out: TextureFormat, level: Arc<Level>, progress: &dyn Fn(f32)) -> Self {
        let s = tier.settings(); let post = Post::new(d, q); let (vf, frag) = (ShaderStages::VERTEX_FRAGMENT, ShaderStages::FRAGMENT);
        // --- images, decoded side by side
        const NAMES: [&str; 28] = ["world/wood_c.webp", "world/wood_n.jpg", "world/steel_n.jpg", "world/cheq_n.jpg", "world/chips.webp", "world/rope_c.webp", "world/rope_n.jpg", "world/sky.webp", "world/cloud_sdf.webp", "world/cloud_sun.webp", "props/wheel_albedo.webp", "props/wheel_orm.webp", "props/wheel_normal.webp", "props/wood_c.webp", "props/wood_n.jpg", "props/metal_d.webp", "props/cheq_n.jpg", "props/bark_c.webp", "props/bark_n.jpg", "props/bark_h.webp", "props/logend_c.webp", "props/logend_n.jpg", "props/cloth_n.jpg", "props/lantern_c.webp", "props/lantern_arm.webp", "mouse/skin_albedo.webp", "mouse/skin_art.webp", "mouse/skin_normal.webp"];
        let imgs: Vec<image::RgbaImage> = std::thread::scope(|t| NAMES.map(|n| t.spawn(move || decode(&read(&assets.join(n)), n))).into_iter().map(|h| h.join().expect("image decoding")).collect()); let img = |n: &str| &imgs[NAMES.iter().position(|x| *x == n).unwrap_or_else(|| panic!("{n} is not listed"))];
        let flipped = |n: &str, k: f32| { let mut i = image::imageops::flip_vertical(img(n)); if k < 1.0 { i = image::imageops::resize(&i, (i.width() as f32 * k) as u32, (i.height() as f32 * k) as u32, image::imageops::FilterType::Triangle) } i };
        progress(0.35);
        // --- shared bindings
        let base = layout(d, vf, &[UNIFORM, STORAGE, STORAGE]); let cmp = BindingType::Sampler(SamplerBindingType::Comparison); let scene = layout(d, vf, &[UNIFORM, STORAGE, STORAGE, depth_tex(false), cmp, tex(TextureViewDimension::Cube), SAMP, TEX, TEX, TEX, SAMP]); let mat_layout = layout(d, frag, &[TEX, TEX, TEX, SAMP]);
        let common = include_str!("shaders/common.wgsl"); let sky_src = include_str!("shaders/sky.wgsl"); let module = |label, src: &str| d.create_shader_module(ShaderModuleDescriptor { label: Some(label), source: ShaderSource::Wgsl(format!("{common}\n{sky_src}\n{src}").into()) });
        let skin_model = Model::parse(&read(&assets.join("mouse/mouse.gltf.json"))); let rig = cheese_core::anim::Rig::new(&skin_model); let head = rig.names.iter().position(|n| n == "head").expect("mouse has a head") as f64;
        let looks = Looks { module: module("scene", include_str!("shaders/scene.wgsl")), layout: pipeline_layout(d, &[&scene, &mat_layout]), shadow_layout: pipeline_layout(d, &[&base]), head, made: HashMap::new() };
        let mut b = Builder { d, q, post: &post, mat_layout, blank: upload(d, q, [1, 1, 1], TextureFormat::Rgba8Unorm, &[255; 4]), meshes: vec![], parts: vec![], materials: vec![] };
        let rep = AddressMode::Repeat; let edge = AddressMode::ClampToEdge; let (ds, ps, cs) = (sampler(d, rep, rep, s.deck_aniso), sampler(d, rep, rep, 8), sampler(d, edge, edge, 8));
        // --- decks
        let dt = |b: &Builder, n: &str, srgb| b.image(&flipped(n, if n.contains("wood") { s.deck_tex } else { 1.0 }), srgb);
        let [wood_c, rope_c] = ["world/wood_c.webp", "world/rope_c.webp"].map(|n| dt(&b, n, true)); let [wood_n, steel_n, cheq_n, chips, rope_n] = ["world/wood_n.jpg", "world/steel_n.jpg", "world/cheq_n.jpg", "world/chips.webp", "world/rope_n.jpg"].map(|n| dt(&b, n, false));
        let wood = b.material(&[&wood_c, &wood_n, &chips], &ds); let steel = b.material(&[&steel_n, &cheq_n, &chips], &ds); let rope = b.material(&[&rope_c, &rope_n], &ds); b.parts.push(Part::Decks);
        let lan = Model::parse(&read(&assets.join("world/lantern.gltf.json"))); let lt = |b: &Builder, i, srgb| b.image(&decode(lan.texture(i), "world/lantern.gltf.json"), srgb); let (lc, ln, lo) = (lt(&b, 1, true), lt(&b, 0, false), lt(&b, 2, false)); let lm = b.material(&[&lc, &ln, &lo], &ps);
        let m = b.mesh(model_mesh(&lan, 0, 1.0)); b.part(m, lm, Look { two_sided: true, ..look("fs_deck_lantern") }, Where::Lanterns); let deck_glass = b.mesh(model_mesh(&lan, 1, 1.0));
        // --- the cheese
        let [w_c, w_o, w_n] = [("props/wheel_albedo.webp", true), ("props/wheel_orm.webp", false), ("props/wheel_normal.webp", false)].map(|(n, srgb)| b.image(img(n), srgb)); let cheese = b.material(&[&w_c, &w_o, &w_n], &cs); let m = b.mesh(model_mesh(&Model::parse(&read(&assets.join("props/wheel.gltf.json"))), 0, 1.0)); let own = b.material(&[&w_c, &w_o, &w_n], &cs); let wheel = (m, own, b.parts.len()); b.item(m, own, look("fs_cheese"), &[Node::Wheel]); // crumbs stay cheese whatever the wheel
        progress(0.55); // --- the mouse
        let [k_c, k_a, k_n] = [("mouse/skin_albedo.webp", true), ("mouse/skin_art.webp", false), ("mouse/skin_normal.webp", false)].map(|(n, srgb)| b.image(img(n), srgb)); let skin_mat = b.material(&[&k_c, &k_a, &k_n], &cs);
        let skin_verts = |prim: usize, extra: &dyn Fn(usize, [f32; 3]) -> [f32; 2]| { let p = skin_model.primitive(0, prim); let (pos, nor, uv, j, w) = (p.f32s("POSITION"), p.f32s("NORMAL"), p.f32s("TEXCOORD_0"), p.attr("JOINTS_0"), p.f32s("WEIGHTS_0"));
            ((0..pos.len() / 3).map(|i| { let v: [f32; 3] = std::array::from_fn(|k| pos[i * 3 + k]); SkinVertex { pos: v, nor: std::array::from_fn(|k| nor[i * 3 + k]), uv: [uv[i * 2], uv[i * 2 + 1]], len_ao: extra(i, v), joints: std::array::from_fn(|k| j[i * 4 + k] as u8), weights: std::array::from_fn(|k| w[i * 4 + k]) } }).collect::<Vec<_>>(), p.index()) };
        let hide = skin_model.primitive(0, 0); let (len, ao) = (hide.f32s("_LEN"), hide.f32s("_AO")); let m = b.mesh(skin_verts(0, &|i, _| [len[i], ao[i]])); b.item(m, skin_mat, Look { vs: "vs_skin", ..look("fs_skin") }, &[Node::Mouse]);
        let eyes = skin_model.primitive(0, 1).f32s("POSITION"); let mid = |right: bool| { let y: Vec<f32> = eyes.chunks_exact(3).filter(|p| (p[0] > 0.0) == right).map(|p| p[1]).collect(); y.iter().sum::<f32>() / y.len() as f32 }; let (ml, mr) = (mid(false), mid(true)); let er = eyes.chunks_exact(3).map(|p| (p[1] - if p[0] > 0.0 { mr } else { ml }).abs()).fold(0.0, f32::max);
        let m = b.mesh(skin_verts(1, &|_, p| [(p[1] - ml) / er, 1.0])); b.item(m, skin_mat, Look { vs: "vs_eye", shadow: false, ..look("fs_eye") }, &[Node::Mouse]);
        let hair = Look { two_sided: true, shadow: false, ..look("") }; let coat = fur::Skin::new(&hide); let m = b.mesh(fur::grow(&coat, s.hairs, 5)); b.item(m, skin_mat, Look { vs: "vs_fur", fs: "fs_fur", ..hair }, &[Node::Mouse]); let m = b.mesh(fur::whiskers(&coat)); b.item(m, skin_mat, Look { vs: "vs_whisker", fs: "fs_whisker", ..hair }, &[Node::Mouse]);
        progress(0.7); // --- props
        let p = props::build(&img("props/bark_h.webp").pixels().map(|p| p[0]).collect::<Vec<_>>()); let pt = |b: &Builder, n: &str, srgb| b.image(&flipped(&format!("props/{n}"), 1.0), srgb); let metal = b.image(img("props/metal_d.webp"), false); let (tc, tn) = (pt(&b, "wood_c.webp", true), pt(&b, "wood_n.jpg", false)); let timber = b.material(&[&tc, &tn, &metal], &ps); let cq = pt(&b, "cheq_n.jpg", false); let steels = b.material(&[&metal, &cq], &ps);
        // the props reuse the deck's rope texture, which is the same file
        let mut pair = |c: &str, n: &str| { let (c, n) = (pt(&b, c, true), pt(&b, n, false)); b.material(&[&c, &n], &ps) }; let bark = pair("bark_c.webp", "bark_n.jpg"); let end = pair("logend_c.webp", "logend_n.jpg"); let gate_rope = b.material(&[&rope_c, &rope_n], &ps); let c = pt(&b, "cloth_n.jpg", false); let cloth = b.material(&[&c], &ps);
        let shades = Shades { deck_wood: wood, deck_steel: steel, deck_rope: rope, timber, steels, rope: gate_rope, cloth };
        b.parts.push(Part::Discs); b.parts.push(Part::Gadgets);
        let m = b.mesh((plain(&p.bark.pos, &p.bark.nor, &p.bark.uv, &[]), p.bark.idx.clone())); b.part(m, bark, look("fs_bark"), Where::Logs(Node::Log)); let m = b.mesh((plain(&p.log_end.pos, &p.log_end.nor, &p.log_end.uv, &[]), p.log_end.idx.clone())); b.part(m, end, look("fs_log_end"), Where::Logs(Node::Log));
        for (g, k, n) in [(&p.chains, props::Skin::Satin, Node::Swing as fn(usize) -> Node), (&p.gantry_wood, props::Skin::Wood, Node::Gantry), (&p.gantry_steel, props::Skin::Satin, Node::Gantry)] { let m = b.geo(g); let (mat, l) = shades.prop(k); b.part(m, mat, l, Where::Logs(n)) }
        let gate = || Where::Finish(vec![Mat4::IDENTITY]); for (k, g) in &p.gate { let m = b.geo(g); let (mat, l) = shades.prop(*k); b.part(m, mat, l, gate()) } let m = b.mesh((plain(&p.flags.pos, &p.flags.nor, &p.flags.uv, &p.flags.flap), p.flags.idx.clone())); b.part(m, cloth, Look { vs: "vs_flag", two_sided: true, ..look("fs_flag") }, gate());
        let k = 1.75f32; let hang = |s: f32, m: Mat4| Mat4::from_translation(Vec3::new(s * (props::GATE_X as f32 + 0.42), props::GATE_H as f32 - 0.72 + 0.26 * 2.5f32.sin() + 0.012 - 0.294 * k, 0.0)) * Mat4::from_rotation_y(s * 0.5) * m; let both = |m: Mat4| Where::Finish(vec![hang(-1.0, m), hang(1.0, m)]); let gl = Model::parse(&read(&assets.join("props/lantern.gltf.json")));
        let [g_c, g_o] = [("props/lantern_c.webp", true), ("props/lantern_arm.webp", false)].map(|(n, srgb)| b.image(img(n), srgb)); let gm = b.material(&[&g_c, &g_o], &ps); let m = b.mesh(model_mesh(&gl, 0, 2.0)); b.part(m, gm, look("fs_gate_lantern"), both(Mat4::from_scale(Vec3::splat(k)))); let gate_glass = b.mesh(model_mesh(&gl, 1, 2.0));
        let mut fl = Geo::new(); fl.lathe(0.0, 0.0, &[[0.001, 0.0], [0.018, 0.015], [0.022, 0.035], [0.013, 0.07], [0.001, 0.11]], Lathe { seg: 12, us: Some(1.0), ..Default::default() }); fl.fix_winding(); let m = b.geo(&fl); b.part(m, gm, Look { vs: "vs_flame", shadow: false, ..look("fs_flame") }, both(Mat4::from_translation(Vec3::new(0.0, 0.085 * k, 0.0))));
        // --- see-through things last; particle items keep the order crumbs, dust, sparks
        let m = b.mesh(crumb()); b.item(m, cheese, look("fs_crumb"), &[Node::World; CRUMBS]); let clear = |fs, blend| Look { blend, shadow: false, ..look(fs) };
        b.part(deck_glass, lm, clear("fs_deck_glass", Blend::Alpha), Where::Lanterns); b.part(gate_glass, gm, clear("fs_gate_glass", Blend::Alpha), both(Mat4::from_scale(Vec3::splat(k))));
        let quad = plain(&[[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]], &[[0.0, 0.0, 1.0]; 4], &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], &[]); let m = b.mesh((quad, vec![0, 1, 2, 0, 2, 3])); b.item(m, gm, clear("fs_dust", Blend::Alpha), &[Node::World; DUST]); let m = b.mesh(cube()); b.item(m, gm, clear("fs_spark", Blend::Add), &[Node::World; SPARKS]);
        let Builder { meshes, parts, materials, mat_layout, .. } = b; let hub = Hub { mesh: wheel.0, material: wheel.1, part: wheel.2, layout: mat_layout, sampler: sampler(d, rep, rep, 8) };
        progress(0.85); // --- sky, light and shadow
        let sky_img = img("world/sky.webp"); let env = sky::environment(d, q, &post, sky_img); let shown = if s.sky_w > 0 { image::imageops::resize(sky_img, s.sky_w, s.sky_w / 8, image::imageops::FilterType::Triangle) } else { sky_img.clone() }; let sky_tex = upload(d, q, [shown.width(), shown.height(), 1], TextureFormat::Rgba8Unorm, &shown); let lut = upload(d, q, [16, 16, 1], TextureFormat::Rg16Float, &sky::halves(&sky::dfg()));
        let shadow = view(&target(d, Desc { w: s.shadow, h: s.shadow, layers: 1, mips: 1, samples: 1, format: DEPTH })); let cloud = color(d, s.cloud.0, s.cloud.1, HDR);
        let globals = buffer(d, size_of::<Globals>() as u64, BufferUsages::UNIFORM); let objects = buffer(d, (MAX_NODES * size_of::<Object>()) as u64, BufferUsages::STORAGE); let bones = buffer(d, (rig.names.len() * 64) as u64, BufferUsages::STORAGE);
        let cmp = d.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, compare: Some(CompareFunction::LessEqual), ..Default::default() }); let (lin, sky_s) = (sampler(d, edge, edge, 1), sampler(d, rep, edge, 1)); use BindingResource::{Sampler as S, TextureView as T}; let own = || [globals.as_entire_binding(), objects.as_entire_binding(), bones.as_entire_binding()];
        let mut all = own().to_vec(); all.extend([T(&shadow), S(&cmp), T(&env), S(&lin), T(&lut), T(&cloud), T(&sky_tex), S(&sky_s)]); let scene_group = group(d, &scene, &all); let shadow_group = group(d, &base, &own());
        let vol = tex(TextureViewDimension::D3); let cl = layout(d, frag, &[vol, vol, SAMP, SAMP]); let volume = sky::volume(d, q, img("world/cloud_sdf.webp"), img("world/cloud_sun.webp")); let cloud_group = group(d, &cl, &[T(&volume), T(&sky::detail(d, q)), S(&sampler(d, rep, edge, 1)), S(&sampler(d, rep, rep, 1))]);
        let full = |label, module: &ShaderModule, layout: &PipelineLayout, vs, fs, constants: &[(&str, f64)], depth: Option<DepthStencilState>, count| d.create_render_pipeline(&RenderPipelineDescriptor { label: Some(label), layout: Some(layout), vertex: VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] }, primitive: Default::default(), depth_stencil: depth, multisample: MultisampleState { count, ..Default::default() },
            fragment: Some(FragmentState { module, entry_point: Some(fs), compilation_options: PipelineCompilationOptions { constants, ..Default::default() }, targets: &[Some(HDR.into())] }), multiview_mask: None, cache: None });
        let cloud_pipe = full("clouds", &module("clouds", include_str!("shaders/clouds.wgsl")), &pipeline_layout(d, &[&base, &cl]), "vs", "fs", &[("STEPS", s.cloud.2), ("GROW", s.cloud.3)], None, 1);
        let sky_pipe = full("sky", &looks.module, &looks.layout, "vs_sky", "fs_sky", &[], Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(false), depth_compare: Some(CompareFunction::LessEqual), stencil: Default::default(), bias: Default::default() }), SAMPLES);
        let r16 = TextureFormat::R16Float; let pp = |e: &str, f: &[TextureFormat], add| post.pipeline(d, e, f, add); let pipes = PostPipes { coc: pp("dof_coc", &[r16, r16], false), soften: pp("dof_soften", &[r16], false), copy: pp("copy", &[r16], false), blur: pp("dof_blur", &[HDR], false), fill: pp("dof_fill", &[HDR], false), mix: pp("dof_mix", &[HDR], false), bright: pp("bloom_bright", &[HDR], false), bloom: std::array::from_fn(|i| pp(&format!("bloom_blur{i}"), &[HDR], false)), add: pp("bloom_add", &[HDR], true), grade: pp("grade", &[out], false) };
        let shared = meshes.len(); let mut r = Renderer { hub, tier, s, post, level: level.clone(), parts, looks, shades, shared, meshes, items: vec![], nodes: vec![], materials, globals, objects, bones, scene_group, shadow_group, shadow, cloud, cloud_pipe, cloud_group, sky_pipe, pipes, t: None, linear_out: out.is_srgb(), profiler: None, drawn: None };
        r.set_course(d, Course::new(level)); r
    }
    /// Puts another wheel under the mouse.
    pub fn set_wheel(&mut self, d: &Device, q: &Queue, w: Wheel) {
        let [c, o, n] = &w.pictures; let views = [(c, true), (o, false), (n, false)].map(|(i, srgb)| image(d, q, &self.post, i, srgb)); let h = &self.hub; let t = |i: usize| BindingResource::TextureView(&views[i]);
        self.materials[h.material] = group(d, &h.layout, &[t(0), t(1), t(2), BindingResource::Sampler(&h.sampler)]); self.meshes[h.mesh] = mesh(d, &w.shape.0, &w.shape.1); if let Part::One(_, _, l, _) = &mut self.parts[h.part] { *l = w.look }
        let (pipe, shadow) = self.looks.get(d, w.look); for i in self.items.iter_mut().filter(|i| i.mesh == h.mesh) { (i.pipe, i.shadow) = (pipe.clone(), shadow.clone()) } self.drawn = None;
    }
    /// Swaps the decks and props; everything else stays loaded.
    pub fn set_course(&mut self, d: &Device, c: Course) {
        self.meshes.truncate(self.shared); self.items.clear(); self.nodes.clear(); self.drawn = None; self.level = c.level;
        let f = self.level.finish; let gate = heading(f.x, f.y, f.z, f.heading); let logs = self.level.pendulums.len();
        let Renderer { parts, items, nodes, meshes, looks, shades, .. } = self;
        let mut add = |mesh: usize, material: usize, l: Look, at: Vec<Node>| if !at.is_empty() {
            let (pipe, shadow) = looks.get(d, l); let reach = match l.vs { "vs" => 0.0, "vs_flag" => 0.3, "vs_flame" => 0.05, _ => 2.0 };
            items.push(Item { reach, mesh, pipe, shadow, material, first: nodes.len() as u32, count: at.len() as u32 }); nodes.extend(at)
        };
        let mut put = |(v, i): &Verts| { meshes.push(mesh(d, v, i)); meshes.len() - 1 };
        for p in parts.iter() { match p {
            Part::Decks => for (k, g, at) in &c.decks { let (mat, l) = shades.deck(*k); add(put(g), mat, l, vec![*at]) },
            Part::Gadgets => for (k, g, at) in &c.gadgets { let (mat, l) = shades.deck(*k); add(put(g), mat, l, at.clone()) },
            Part::Discs => for (i, t) in c.discs.iter().enumerate() { for (k, g) in t { let (mat, l) = shades.prop(*k); add(put(g), mat, l, vec![Node::Disc(i)]) } },
            Part::One(mesh, mat, l, at) => add(*mesh, *mat, *l, match at { Where::At(n) => n.clone(), Where::Lanterns => c.lanterns.clone(), Where::Logs(f) => (0..logs).map(f).collect(), Where::Finish(m) => m.iter().map(|m| Node::Fixed(gate * *m)).collect() }),
        } }
        assert!(nodes.len() <= MAX_NODES, "course has too many moving parts");
    }
    pub fn tier(&self) -> Tier { self.tier }

    fn targets(&self, d: &Device, w: u32, h: u32, bw: u32, bh: u32) -> Targets {
        let ms = |format| view(&target(d, Desc { w, h, layers: 1, mips: 1, samples: SAMPLES, format })); let (msaa, depth, col) = (ms(HDR), ms(DEPTH), color(d, w, h, HDR)); let r16 = TextureFormat::R16Float; let p = &self.post; let zero = [[0.0; 4]; 3]; let size = [w as f32, h as f32, 1.0 / w as f32, 1.0 / h as f32]; let sized = [size, [0.0; 4], [0.0; 4]];
        let dof = self.s.dof.then(|| { let (hw, hh) = (w.div_ceil(2), h.div_ceil(2)); let full = |f| color(d, w, h, f); let half = |f| color(d, hw, hh, f); let (near, far, soft, small, blur, fills, out) = (full(r16), full(r16), [full(r16), full(r16)], half(r16), half(HDR), [half(HDR), half(HDR)], full(HDR)); let step = |x, y| [size, [x, y, 0.0, 0.0], [0.0; 4]];
            Dof { coc: p.draw(d, &[], Extra::Depth(&depth), zero), soften: [p.draw(d, &[&near], Extra::None, step(size[2], 0.0)), p.draw(d, &[&soft[0]], Extra::None, step(0.0, size[3]))], shrink: p.draw(d, &[&soft[1]], Extra::None, zero), blurs: [p.draw(d, &[&col, &small], Extra::None, sized), p.draw(d, &[&col, &far], Extra::None, sized)], fill: p.draw(d, &[&blur], Extra::None, sized), mix: p.draw(d, &[&col, &fills[0], &fills[1]], Extra::None, zero), near, far, soft, half: small, blur, fills, out } });
        let bloom = self.s.bloom.then(|| { let (mut x, mut y) = (bw / 2, bh / 2); let bright = color(d, x, y, HDR); let out = color(d, x, y, HDR); let (mut hs, mut vs, mut blurs) = (vec![], vec![], vec![]); let k = |i: usize| { let f = 1.0 - 0.2 * i as f32; (f + (1.2 - f - f) * 0.6) * 0.16 };
            for k in 0..5 { let (a, b) = (color(d, x, y, HDR), color(d, x, y, HDR)); let from = vs.last().unwrap_or(&bright); let step = |dx: f32, dy: f32| [[0.0; 4], [dx / x.max(1) as f32, dy / y.max(1) as f32, k as f32, 0.0], [0.0; 4]]; blurs.push([p.draw(d, &[from], Extra::None, step(1.0, 0.0)), p.draw(d, &[&a], Extra::None, step(0.0, 1.0))]); hs.push(a); vs.push(b); x /= 2; y /= 2 }
            let adds = vs.iter().enumerate().map(|(i, v)| p.draw(d, &[v], Extra::None, [[0.0; 4], [k(i), 0.0, 0.0, 0.0], [0.0; 4]])).collect(); Bloom { pick: p.draw(d, &[&col], Extra::None, zero), bright, h: hs, v: vs, out, blurs, adds } });
        let mut last = vec![dof.as_ref().map_or(&col, |d| &d.out)]; if let Some(b) = &bloom { last.push(&b.out) } let grade = p.draw(d, &last, Extra::None, zero); Targets { w, h, msaa, depth, color: col, dof, bloom, grade }
    }

    /// `still`: nothing has moved since the last call, so the finished picture can be shown again.
    pub fn render(&mut self, d: &Device, q: &Queue, e: &mut CommandEncoder, out: &TextureView, (bw, bh): (u32, u32), f: &Frame, still: bool) {
        let (w, h) = (bw.max(8), bh.max(8)); if self.t.as_ref().is_none_or(|t| (t.w, t.h) != (w, h)) { self.t = Some(self.targets(d, w, h, bw, bh)) } let t = self.t.as_ref().expect("just made");
        if still && self.drawn == Some((w, h)) { t.grade.run(e, &self.pipes.grade, &[out], LoadOp::Clear(Color::BLACK)); return } self.drawn = Some((w, h));
        // --- uniforms
        let aspect = bw as f32 / bh as f32; let proj = glam::camera::rh::proj::directx::perspective(f.fov.to_radians(), aspect, NEAR, FAR); let view = f.camera.inverse(); let cam = f.camera.w_axis.truncate(); let span = self.tier.shadow_span() as f32; let light = glam::camera::rh::proj::directx::orthographic(-span, span, -span, span, 1.0, 70.0) * glam::camera::rh::view::look_at_mat4(f.sun, f.sun_target, Vec3::Y);
        let th = (f.fov.to_radians() / 2.0).tan() * 1.12; let ax = |c: Vec4, k: f32, w: u32| (c.truncate().normalize() * k).extend(w as f32); let c = &f.camera;
        let air = air(self.level.look.mood); let g = Globals { sky_low: air.low.extend(0.0), sky_high: air.high.extend(0.0), env_tint: air.env.extend(0.0), sun_tint: air.sun.extend(air.glow), view_proj: proj * view, view, cam_world: *c, light_vp: light, cam: cam.extend(f.time), cam_local: f.mouse.inverse() * cam.extend(1.0), sun_dir: (f.sun - f.sun_target).normalize().extend(0.0), sun_col: Vec4::new(5.0 * air.sun.x, 0.6938717 * 5.0 * air.sun.y, 0.3915725 * 5.0 * air.sun.z, 0.0), cloud_r: ax(c.x_axis, th * aspect, self.s.cloud.0), cloud_u: ax(c.y_axis, th, self.s.cloud.1), cloud_f: ax(-c.z_axis, 1.0, 0), wind: Vec4::new(-f.time * 0.35, 0.0, -f.time * 0.2, 0.0),
            screen: Vec4::new(w as f32, h as f32, proj.x_axis.x, proj.y_axis.y), life: Vec4::new(f.breath, f.blink, f.whisk, f.whisk_fwd), drag: f.drag.extend(self.s.hair_w), flags: Vec4::new(self.s.aniso as u8 as f32, self.s.glow as u8 as f32, self.s.shadow as f32, 1.8) };
        q.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g)); q.write_buffer(&self.bones, 0, bytemuck::cast_slice(&f.bones)); let mut objs: Vec<Object> = self.nodes.iter().map(|n| object(n.matrix(&self.level, f), n.extra(&self.level, f))).collect(); let n = self.items.len(); let sets = [(n - 5, &f.crumbs), (n - 2, &f.dust), (n - 1, &f.sparks)]; let count = |i: usize| sets.iter().find(|s| s.0 == i).map_or(self.items[i].count, |s| (s.1.len() as u32).min(self.items[i].count));
        for (i, set) in sets { for (k, (m, a)) in set.iter().take(self.items[i].count as usize).enumerate() { objs[self.items[i].first as usize + k] = object(*m, *a) } } q.write_buffer(&self.objects, 0, bytemuck::cast_slice(&objs)); let write = |dr: &Draw, u: [[f32; 4]; 3]| q.write_buffer(&dr.u, 0, bytemuck::cast_slice(&u));
        // --- what can be seen, always in the same order: it decides which of two touching surfaces shows
        let seen = |vp: &Mat4| { let planes = planes(vp); move |c: Vec3, r: f32| planes.iter().all(|p| p.truncate().dot(c) + p.w >= -r) }; let (in_view, in_light) = (seen(&(proj * view)), seen(&light)); let mut view_list: Vec<(usize, u32, u32)> = vec![]; let mut shadow_list: Vec<(usize, u32, u32)> = vec![];
        for (i, it) in self.items.iter().enumerate() { let b = self.meshes[it.mesh].bounds; let particles = i == n - 5 || i >= n - 2; let (mut a, mut z, mut sa, mut sz) = (u32::MAX, 0, u32::MAX, 0);
            for k in it.first..it.first + count(i) { let m = &objs[k as usize].model; let c = m.transform_point3(b.truncate()); let r = b.w * m.x_axis.truncate().length() + it.reach; if particles || in_view(c, r) { a = a.min(k); z = z.max(k + 1) } if it.shadow.is_some() && (particles || in_light(c, r)) { sa = sa.min(k); sz = sz.max(k + 1) } }
            if z > a { view_list.push((i, a, z)) } if sz > sa { shadow_list.push((i, sa, sz)) } }
        let first_clear = n - 4;
        let clear = LoadOp::Clear(Color::BLACK); let depth_ops = |store| Some(Operations { load: LoadOp::Clear(1.0), store });
        if let Some(p) = &mut self.profiler { p.mark(e, "start") }
        // --- shadow
        { let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("shadow"), depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &self.shadow, depth_ops: depth_ops(StoreOp::Store), stencil_ops: None }), ..Default::default() }); p.set_bind_group(0, &self.shadow_group, &[]);
          for &(i, a, z) in &shadow_list { let it = &self.items[i]; let Some(s) = &it.shadow else { continue }; let m = &self.meshes[it.mesh]; p.set_pipeline(s); p.set_vertex_buffer(0, m.vb.slice(..)); p.set_index_buffer(m.ib.slice(..), IndexFormat::Uint32); p.draw_indexed(0..m.count, 0, a..z) } }
        if let Some(p) = &mut self.profiler { p.mark(e, "shadow") }
        // --- clouds
        { let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("clouds"), color_attachments: &[attach(&self.cloud, clear)], ..Default::default() }); p.set_pipeline(&self.cloud_pipe); p.set_bind_group(0, &self.shadow_group, &[]); p.set_bind_group(1, &self.cloud_group, &[]); p.draw(0..3, 0..1) }
        if let Some(p) = &mut self.profiler { p.mark(e, "clouds") }
        // --- scene: solid things, then sky behind them, then see-through things
        { let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("scene"), color_attachments: &[Some(RenderPassColorAttachment { view: &t.msaa, depth_slice: None, resolve_target: Some(&t.color), ops: Operations { load: clear, store: StoreOp::Discard } })], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: depth_ops(if t.dof.is_some() { StoreOp::Store } else { StoreOp::Discard }), stencil_ops: None }), ..Default::default() }); p.set_bind_group(0, &self.scene_group, &[]);
          let mut sky = false; let backdrop = |p: &mut RenderPass| { p.set_pipeline(&self.sky_pipe); p.set_bind_group(1, &self.materials[0], &[]); p.draw(0..3, 0..1) };
          for &(i, a, z) in &view_list { if i >= first_clear && !sky { sky = true; backdrop(&mut p) } let it = &self.items[i]; let m = &self.meshes[it.mesh]; p.set_pipeline(&it.pipe); p.set_bind_group(1, &self.materials[it.material], &[]); p.set_vertex_buffer(0, m.vb.slice(..)); p.set_index_buffer(m.ib.slice(..), IndexFormat::Uint32); p.draw_indexed(0..m.count, 0, a..z) } if !sky { backdrop(&mut p) } }
        if let Some(p) = &mut self.profiler { p.mark(e, "scene") }
        // --- lens and grade
        let pp = &self.pipes; let size = [w as f32, h as f32, 1.0 / w as f32, 1.0 / h as f32];
        if let Some(x) = &t.dof { write(&x.coc, [size, [f.focus, f.focus_range, 0.0, 0.0], [NEAR, FAR, 0.0, 0.0]]); for dr in x.blurs.iter().chain([&x.fill]) { write(dr, [size, [0.0, 0.0, f.bokeh, 0.0], [0.0; 4]]) }
            x.coc.run(e, &pp.coc, &[&x.near, &x.far], clear); x.soften[0].run(e, &pp.soften, &[&x.soft[0]], clear); x.soften[1].run(e, &pp.soften, &[&x.soft[1]], clear); x.shrink.run(e, &pp.copy, &[&x.half], clear); for i in 0..2 { if f.bokeh < 0.05 { x.blurs[i].run(e, &pp.blur, &[&x.fills[i]], clear) } else { x.blurs[i].run(e, &pp.blur, &[&x.blur], clear); x.fill.run(e, &pp.fill, &[&x.fills[i]], clear) } } x.mix.run(e, &pp.mix, &[&x.out], clear) }
        if let Some(p) = &mut self.profiler { p.mark(e, "focus") }
        if let Some(b) = &t.bloom { b.pick.run(e, &pp.bright, &[&b.bright], clear); for i in 0..5 { b.blurs[i][0].run(e, &pp.bloom[i], &[&b.h[i]], clear); b.blurs[i][1].run(e, &pp.bloom[i], &[&b.v[i]], clear) } for (i, a) in b.adds.iter().enumerate() { a.run(e, &pp.add, &[&b.out], if i == 0 { clear } else { LoadOp::Load }) } }
        if let Some(p) = &mut self.profiler { p.mark(e, "bloom") }
        write(&t.grade, [size, [t.bloom.is_some() as u8 as f32, f.time, self.linear_out as u8 as f32, air.colour], [0.0; 4]]); t.grade.run(e, &pp.grade, &[out], clear); if let Some(p) = &mut self.profiler { p.mark(e, "grade"); p.finish(e) }
    }
}
