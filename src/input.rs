//! Keyboard and gamepad, smoothed into lean, throttle and hop. Ported from js/ui.js.
use bevy::{input::gamepad::{Gamepad, GamepadAxis, GamepadButton}, prelude::*}; use cheese_core::physics::sign;
const HOP_BUFFER: f64 = 0.14; const TWICE: f64 = 0.45;
#[derive(Default)] pub struct Controls { lean: f64, throttle: f64, pad: [f64; 2], hop: Option<f64>, boost: bool, pub pause: bool, /// back to the checkpoint
    pub restart: bool, /// back to the start: the same key twice
    pub over: bool, since: Option<f64> }
fn toward(v: f64, t: f64, up: f64, back: f64, dt: f64) -> f64 { let r = if t == 0.0 || sign(t) != sign(if v == 0.0 { t } else { v }) { back } else { up } * dt; if (t - v).abs() <= r { t } else { v + sign(t - v) * r } }
fn dead(v: f64, d: f64) -> f64 { if v.abs() < d { 0.0 } else { sign(v) * (v.abs() - d) / (1.0 - d) } }
impl Controls {
    pub fn release(&mut self) { *self = Controls::default() }
    pub fn read(&mut self, dt: f64, keys: &ButtonInput<KeyCode>, pads: &Query<&Gamepad>, riding: bool, binds: [KeyCode; 6], steer: f64) {
        let [left, right, roll, brake, hop, back] = binds; let on = |own, arrow| (riding && (keys.pressed(own) || (!binds.contains(&arrow) && keys.pressed(arrow)))) as u8 as f64; // the arrows work too, unless they have been given another job
        let ms = dt.min(0.1) * 1000.0; use KeyCode::*;
        self.lean = toward(self.lean, (on(right, ArrowRight) - on(left, ArrowLeft)) * steer.min(1.0), steer / 90.0, steer.max(1.0) / 55.0, ms); self.throttle = toward(self.throttle, on(roll, ArrowUp) - on(brake, ArrowDown), 1.0 / 110.0, 1.0 / 70.0, ms);
        self.hop = self.hop.map(|t| t + dt).filter(|t| *t < HOP_BUFFER); if riding && keys.just_pressed(hop) { self.hop = Some(0.0) } let mut again = riding && keys.just_pressed(back); self.pad = [0.0; 2]; self.boost = riding && crate::settings::boost_keys(binds).any(|k| keys.pressed(k));
        if let Some(g) = pads.iter().next() {
            use GamepadButton as B; let b = |k| g.get(k).unwrap_or(0.0) as f64; let x = dead(g.get(GamepadAxis::LeftStickX).unwrap_or(0.0) as f64, 0.14); let y = dead(g.get(GamepadAxis::LeftStickY).unwrap_or(0.0) as f64, 0.3);
            self.pad = [(sign(x) * x.abs().powf(1.35) * steer + b(B::DPadRight) - b(B::DPadLeft)).clamp(-1.0, 1.0), (b(B::RightTrigger2).max(y).max(b(B::DPadUp)) - b(B::LeftTrigger2).max(-y).max(b(B::DPadDown))).clamp(-1.0, 1.0)];
            if g.just_pressed(B::South) { self.hop = Some(0.0) } again |= g.just_pressed(B::East); self.pause |= g.just_pressed(B::Start); self.boost |= riding && (g.pressed(B::RightTrigger) || g.pressed(B::West));
        }
        self.back(dt, again);
    }
    fn back(&mut self, dt: f64, pressed: bool) { self.since = self.since.map(|t| t + dt).filter(|t| *t < TWICE); if pressed { if self.since.take().is_some() { self.over = true } else { self.restart = true; self.since = Some(0.0) } } }
    pub fn input(&self) -> cheese_core::physics::Input { let pick = |a: f64, b: f64| if b.abs() > a.abs() { b } else { a }; cheese_core::physics::Input { lean: pick(self.lean, self.pad[0]), throttle: pick(self.throttle, self.pad[1]), jump: self.hop.is_some(), boost: self.boost } }
    pub fn jump_used(&mut self) { self.hop = None }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pressing_back_twice_starts_the_run_over() {
        let press = |gap: f64| { let mut c = Controls::default(); c.back(0.01, true); assert!(c.restart && !c.over); c.restart = false; c.back(gap, false); c.back(0.01, true); (c.restart, c.over) };
        assert_eq!((press(0.2), press(0.6)), ((false, true), (true, false)));
    }
}
