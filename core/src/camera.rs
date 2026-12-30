//! One orbit rig around the wheel for every shot, ported from js/camera.js.
use crate::physics::Ride; use glam::DVec3;
#[derive(Clone, Copy, Debug)]
pub struct Shot { pub az: f64, pub dist: f64, pub h: f64, pub look: f64, pub ahead: f64, pub fov: f64, pub side: f64, pub focus: f64 } // az: 0 = behind the mouse, PI = in front
pub const TITLE: Shot = Shot { az: 2.42, dist: 2.25, h: 1.32, look: 1.42, ahead: 0.0, fov: 34.0, side: -0.62, focus: 1.0 };
/// Close to the wheel, which stands to the right of the cards on the skins page.
pub const WHEEL: Shot = Shot { az: 2.05, dist: 2.35, h: 0.92, look: 0.62, ahead: 0.0, fov: 34.0, side: -0.66, focus: 1.0 };
pub const CHASE: Shot = Shot { az: 0.0, dist: 2.9, h: 1.86, look: 0.98, ahead: 1.3, fov: 49.0, side: 0.0, focus: 0.0 };
pub const WIN: Shot = Shot { az: 2.55, dist: 2.5, h: 1.35, look: 1.35, ahead: 0.0, fov: 36.0, side: -0.5, focus: 1.0 };
fn damp(a: f64, b: f64, k: f64, dt: f64) -> f64 { a + (b - a) * (1.0 - (-k * dt).exp()) }
#[derive(Clone, Copy)] struct Free { pos: DVec3, at: DVec3, target: DVec3 }
pub struct CameraRig { pub s: Shot, to: Shot, rate: f64, p: DVec3, heading: f64, y: f64, pub shake: f64, look: DVec3, roll: f64, free: Option<Free>, /// a wider view while boosting
    kick: f64, /// the height it is heading for; following this and not the wheel keeps every start and landing smooth
    lift: f64, air: f64, t: f64, pub pos: DVec3, pub up: DVec3, /// vertical, in degrees
    pub fov: f64 }
impl Default for CameraRig { fn default() -> Self { CameraRig { s: TITLE, to: TITLE, rate: 2.2, p: DVec3::ZERO, heading: 0.0, y: 0.0, shake: 0.0, look: DVec3::ZERO, roll: 0.0, free: None, kick: 0.0, lift: 0.0, air: 0.0, t: 0.0, pos: DVec3::ZERO, up: DVec3::Y, fov: 50.0 } } }
impl CameraRig {
    pub fn shot(&mut self, to: Shot, rate: f64) { self.to = to; self.rate = rate; self.free = None }
    pub fn cut(&mut self, to: Shot) { self.shot(to, 2.2); self.s = to; self.s.dist *= 1.18 }
    pub fn snap(&mut self, r: &Ride) { self.p = DVec3::new(r.x, r.y, r.z); self.y = r.y; self.lift = r.y; self.heading = r.heading; self.free = None }
    /// Stay put and follow a tumbling body, from high enough to see it over the edge of the deck.
    pub fn watch(&mut self, target: DVec3) { let (pos, at) = (self.pos, self.look); self.free.get_or_insert(Free { pos, at, target }).target = target }
    pub fn target(&self) -> DVec3 { self.look }
    pub fn update(&mut self, dt: f64, r: &Ride, aspect: f64) {
        self.t += dt; let (to, k) = (self.to, self.rate); let s = &mut self.s;
        for (a, b) in [(&mut s.az, to.az), (&mut s.dist, to.dist), (&mut s.h, to.h), (&mut s.look, to.look), (&mut s.ahead, to.ahead), (&mut s.fov, to.fov), (&mut s.side, to.side), (&mut s.focus, to.focus)] { *a = damp(*a, b, k, dt) }
        let s = self.s; let tall = ((1.25 - aspect) / 0.7).clamp(0.0, 1.0); let chase = 1.0 - s.focus; let speed = r.v.max(0.0);
        self.kick = damp(self.kick, r.boosting as u8 as f64, 5.0, dt); let fov = s.fov + chase * (speed * 0.9 + 9.0 * self.kick) + tall * (chase * 14.0 + s.focus * 12.0); if (fov - self.fov).abs() > 0.01 { self.fov = fov }
        if let Some(f) = &mut self.free { f.at = f.at.lerp(f.target, 1.0 - (-6.0 * dt).exp()); f.pos.y = damp(f.pos.y, (f.target.y + 1.7).max(r.last_top + 2.6), 1.5, dt); self.look = f.at; self.pos = f.pos; self.up = DVec3::Y; return }
        self.p.x = damp(self.p.x, r.x, 22.0, dt); self.p.z = damp(self.p.z, r.z, 22.0, dt); 
        // Hops are for the mouse to show. The camera rises with only part of one, but with all of a high bounce, or the mouse would leave the picture.
        // It looks a moment ahead and eases in twice, so that neither taking off nor landing jolts it.
        self.air = if r.grounded { 0.0 } else { self.air + dt }; let hop = r.y - r.last_top; let soon = (hop + r.vy * 0.14 * (self.air / 0.1).min(1.0)).max(0.0);
        self.lift = damp(self.lift, if r.grounded || hop < 0.0 { r.y } else { r.last_top + 0.6 * soon.min(1.1) + (soon - 1.1).max(0.0) }, 14.0, dt); self.y = damp(self.y, self.lift, 14.0, dt);
        let turn = r.heading - self.heading; self.heading += turn.sin().atan2(turn.cos()) * (1.0 - (-3.6 * dt).exp());
        let a = self.heading + std::f64::consts::PI - s.az + s.focus * (self.t * 0.23).sin() * 0.16; let dist = s.dist * (1.0 + tall * (s.focus * 0.75 + chase * 0.12)); let (fx, fz) = (a.sin(), -a.cos());
        let (hx, hz) = (self.heading.sin(), -self.heading.cos()); let side = s.side * (1.0 - tall);
        self.pos = DVec3::new(self.p.x + fx * dist, self.y + s.h + speed * 0.03 * chase, self.p.z + fz * dist);
        self.look = DVec3::new(self.p.x + hx * s.ahead + fz * side, self.y + s.look + chase * 0.12 + tall * s.focus * 0.42, self.p.z + hz * s.ahead - fx * side);
        if self.shake > 0.001 { self.pos.x += (self.t * 71.0).sin() * self.shake * 0.05; self.pos.y += (self.t * 93.0).sin() * self.shake * 0.06; self.shake *= (-9.0 * dt).exp() }
        self.roll = damp(self.roll, r.lean * 0.1 * chase, 6.0, dt); self.up = DVec3::new(self.roll.sin() * -hz, self.roll.cos(), self.roll.sin() * hx);
    }
}
