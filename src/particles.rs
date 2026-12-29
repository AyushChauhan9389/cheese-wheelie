//! Crumbs, dust and sparks. Ported from js/props.js.
use cheese_core::geo::Rng; use glam::{DVec3, Mat4, Quat, Vec3};
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Kind { Crumbs, Dust, Sparks }
#[derive(Clone, Copy, Default)] struct Bit { p: DVec3, v: DVec3, s: f64, w: f64, r: f64, life: f64, max: f64, floor: Option<f64> }
struct Set { bits: Vec<Bit>, next: usize }
pub struct Particles { sets: [Set; 3], r: Rng }
const KINDS: [Kind; 3] = [Kind::Crumbs, Kind::Dust, Kind::Sparks];
impl Default for Particles { fn default() -> Self { Particles { sets: [72, 40, 80].map(|n| Set { bits: vec![Bit::default(); n], next: 0 }), r: Rng::new(1) } } }
impl Particles {
    pub fn burst(&mut self, at: DVec3, v: DVec3, kind: Kind) {
        let n = match kind { Kind::Crumbs => 16, Kind::Dust => 11, Kind::Sparks => 22 };
        for _ in 0..n { let mut q = || self.r.next(); let a = q() * std::f64::consts::TAU; let r = q(); let d = DVec3::new(a.cos(), 0.0, a.sin()); let side = DVec3::new(v.x, 0.0, v.z);
            let b = match kind {
                Kind::Crumbs => Bit { p: at + d * 0.1 + DVec3::Y * 0.05, v: side + d * (0.4 + r * 1.1) + DVec3::Y * (v.y * 0.7 + 0.5 + q() * 1.6), s: 0.007 + 0.021 * q().powf(2.2), w: (q() - 0.5) * 16.0, r: a, life: 1.5 + q() * 0.8, max: 1.0, floor: Some(at.y - 0.08) },
                Kind::Dust => Bit { p: at + d * 0.12 + DVec3::Y * 0.03, v: side * 0.5 + d * (0.35 + r * 0.7) + DVec3::Y * (0.12 + q() * 0.3), s: 0.10 + q() * 0.12, life: 0.7 + q() * 0.6, max: 1.2, ..Default::default() },
                Kind::Sparks => Bit { p: at + DVec3::Y * 0.02, v: side * 0.8 + d * (0.6 + r * 2.4) + DVec3::Y * (0.6 + q() * 2.4), life: 0.22 + q() * 0.4, max: 0.6, floor: Some(at.y), ..Default::default() },
            };
            let s = &mut self.sets[kind as usize]; s.next = (s.next + 1) % s.bits.len(); s.bits[s.next] = b }
    }
    /// One wisp of dust carried by the wind.
    pub fn wisp(&mut self, at: DVec3, v: DVec3) { let s = &mut self.sets[Kind::Dust as usize]; s.next = (s.next + 1) % s.bits.len(); s.bits[s.next] = Bit { p: at, v, s: 0.07 + self.r.next() * 0.08, life: 0.8, max: 1.2, ..Default::default() } }
    pub fn update(&mut self, dt: f64) {
        for (kind, set) in KINDS.into_iter().zip(&mut self.sets) { for q in set.bits.iter_mut().filter(|q| q.life > 0.0) {
            q.life -= dt; if kind == Kind::Dust { let k = (-3.2 * dt).exp(); q.v.x *= k; q.v.z *= k; q.v.y *= (-1.6 * dt).exp() } else { q.v.y -= 9.8 * dt * if kind == Kind::Sparks { 0.7 } else { 1.0 } } q.p += q.v * dt;
            if let Some(f) = q.floor && q.p.y < f && q.v.y < 0.0 { q.p.y = f; q.v *= DVec3::new(0.6, -0.32, 0.6); q.w *= 0.5 } q.r += q.w * dt;
        } }
    }
    /// Placement and strength of every live bit. Dust turns to face the camera.
    pub fn instances(&self, kind: Kind, camera: Quat) -> Vec<(Mat4, f32)> {
        self.sets[kind as usize].bits.iter().filter(|q| q.life > 0.0).map(|q| { let p = q.p.as_vec3(); let f = (q.life / q.max).max(0.0) as f32; match kind {
            Kind::Crumbs => { let r = q.r as f32; let rot = Quat::from_rotation_x(r) * Quat::from_rotation_y(r * 0.7) * Quat::from_rotation_z(r * 1.3); (Mat4::from_scale_rotation_translation(Vec3::splat((q.s * (q.life * 5.0).min(1.0)) as f32), rot, p), 1.0) }
            Kind::Dust => (Mat4::from_scale_rotation_translation(Vec3::splat(q.s as f32 * (1.0 + (1.0 - f) * 2.6)), camera, p), 0.5 * (f * 1.6).min(1.0) * ((1.15 - f) * 5.0).min(1.0)),
            Kind::Sparks => { let l = q.v.length().max(1e-6) as f32; (Mat4::from_scale_rotation_translation(Vec3::new(0.0045, 0.012 + l * 0.022, 0.0045), Quat::from_rotation_arc(Vec3::Y, q.v.as_vec3() / l), p), f) }
        } }).collect()
    }
}
