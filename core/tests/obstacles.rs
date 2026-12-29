//! Every obstacle has to do its job when the wheel meets it. The bot avoids them, so it cannot tell.
use cheese_core::{generate::BOUNCE, level::*, physics::*}; use std::sync::Arc;

/// One long deck heading for -Z with its top at 0, and the wheel at its near end.
fn deck(motion: Motion) -> Level {
    let far = Spot { x: 0.0, y: 0.0, z: 500.0, heading: 0.0 };
    Level { surfaces: vec![Surface { id: "test", motion, style: Style::Boards, rail: Rail::None, mat: Mat::Wood, x: 0.0, z: -20.0, width: 8.0, thick: 0.5, kind: Kind::Box { length: 44.0, heading: 0.0, top: 0.0 } }], checkpoints: vec![Spot::default()], finish: far, ..Default::default() }
}
fn barrel(z: f64) -> Pole { Pole { pos: [0.0, BARREL_H / 2.0, z], r: BARREL_R, h: BARREL_H, barrel: true } }
/// Rides for a while, keeping upright, and returns the wheel with everything that happened.
fn go(l: Level, secs: f64, throttle: f64) -> (Ride, Vec<Event>) {
    let mut r = Ride::new(Arc::new(l)); let mut all = vec![];
    for _ in 0..(secs * 120.0) as usize { let lean = (-9.0 * r.lean - 1.3 * r.lean_rate - 2.0 * r.heading).clamp(-1.0, 1.0); r.step(1.0 / 120.0, Input { lean, throttle, jump: false }); all.append(&mut r.events) } (r, all)
}
#[test] fn a_barrel_stops_a_fast_wheel() {
    let mut l = deck(Motion::Still); l.posts.push(barrel(-8.0)); let (r, _) = go(l, 6.0, 1.0); assert_eq!(r.crash, Some(Crash::Bonk), "rode on to {}", r.z); assert!(r.z > -8.0 + BARREL_R, "stopped inside the barrel, at {}", r.z);
}
#[test] fn a_barrel_bumps_a_slow_wheel() {
    let mut l = deck(Motion::Still); l.posts.push(barrel(-2.0)); let (r, all) = go(l, 6.0, 0.25); assert!(all.iter().any(|e| matches!(e, Event::Bump))); assert!(r.crash.is_none()); assert!(r.z > -2.0 + BARREL_R, "went into the barrel, to {}", r.z);
}
#[test] fn a_lantern_post_is_solid_too() { let mut l = deck(Motion::Still); l.solid_posts = true; l.posts.push(Pole { pos: [0.0, 0.875, -8.0], r: 0.102, h: 1.75, barrel: false }); assert_eq!(go(l, 6.0, 1.0).0.crash, Some(Crash::Bonk)) }
#[test] fn a_belt_carries_the_wheel() { let (r, _) = go(deck(Motion::Belt { speed: 2.0 }), 2.0, 0.0); assert!(r.z < -1.5, "only got to {}", r.z); let (still, _) = go(deck(Motion::Still), 2.0, 0.0); assert!(still.z.abs() < 0.2) }
#[test] fn a_sliding_deck_takes_the_wheel_along() { let (r, _) = go(deck(Motion::Slide { dir: [1.0, 0.0], amp: 2.0, period: 4.0, phase: 0.0 }), 1.0, 0.0); assert!((r.x - 2.0).abs() < 0.4, "at {}", r.x) }
#[test] fn a_pad_throws_the_wheel() { let (_, all) = go(deck(Motion::Bounce { up: BOUNCE }), 0.5, 0.0); assert!(all.iter().any(|e| matches!(e, Event::Bounce))); let (r, _) = go(deck(Motion::Bounce { up: BOUNCE }), 0.6, 0.0); assert!(r.y > 2.0, "only {} high", r.y) }
#[test] fn crumbling_boards_drop_the_wheel() { let (r, all) = go(deck(Motion::Crumble { hold: 1.0 }), 0.9, 0.0); assert!(r.grounded && all.iter().any(|e| matches!(e, Event::Crack))); let (r, _) = go(deck(Motion::Crumble { hold: 1.0 }), 2.5, 0.0); assert_eq!(r.crash, Some(Crash::Fall)) }
#[test] fn a_beam_sweeps_the_wheel_off() { let mut l = deck(Motion::Still); l.sweepers.push(Sweeper { x: 2.0, z: 0.0, top: 0.0, length: 4.0, omega: 1.5, phase: 0.0 }); let (r, _) = go(l, 4.5, 0.0); assert_eq!(r.crash, Some(Crash::Sweep)) }
#[test] fn a_fan_blows_the_wheel_sideways() {
    let mut l = deck(Motion::Still); l.fans.push(Fan { x: 0.0, z: 0.0, top: 0.0, heading: std::f64::consts::FRAC_PI_2, half: 3.0, back: 3.0, force: 3.0, period: 4.0, phase: 0.0 }); let mut r = Ride::new(Arc::new(l)); let mut most = 0.0f64; for _ in 0..240 { r.step(1.0 / 120.0, Input::default()); most = most.max(r.lean); if r.crash.is_some() { break } } assert!(most > 0.1, "leaned only {most}");
}
#[test] fn cheese_from_a_cannon_wipes_out() {
    let mut l = deck(Motion::Still); l.cannons.push(Cannon { x: -4.6, z: 0.0, top: 0.0, heading: std::f64::consts::FRAC_PI_2, reach: 6.0, speed: 6.0, period: 3.0, phase: 0.0 }); assert_eq!(go(l, 2.0, 0.0).0.crash, Some(Crash::Goo));
}
#[test] fn sticky_cheese_slows_the_wheel() {
    let mut l = deck(Motion::Still); l.puddles.push(Puddle { x: 0.0, z: -9.0, top: 0.0, r: 3.0 }); let (r, all) = go(l, 4.0, 1.0); let (free, _) = go(deck(Motion::Still), 4.0, 1.0); assert!(all.iter().any(|e| matches!(e, Event::Squelch))); assert!(r.z > free.z + 1.0, "{} against {}", r.z, free.z);
}
/// Rolls up to speed, then steers hard to the right for a second: how far sideways the wheel got.
fn swerve(m: Motion) -> f64 { let mut r = Ride::new(Arc::new(deck(m))); for i in 0..420 { let lean = if i > 330 { 1.0 } else { (-9.0 * r.lean - 1.3 * r.lean_rate - 2.0 * r.heading).clamp(-1.0, 1.0) }; r.step(1.0 / 120.0, Input { lean, throttle: 0.8, jump: false }) } r.x }
#[test] fn a_slippery_deck_ignores_the_steering_for_a_while() { let (ice, wood) = (swerve(Motion::Slip { grip: 1.2, cheese: false }), swerve(Motion::Still)); assert!(wood > 0.2 && ice < wood * 0.6, "ice {ice}, wood {wood}") }
#[test] fn a_flipping_block_drops_the_wheel() { let m = Motion::Flip { period: 4.0, phase: 1.0 }; assert!(go(deck(m), 2.8, 0.0).0.grounded); assert_eq!(go(deck(m), 5.0, 0.0).0.crash, Some(Crash::Fall)) }
#[test] fn a_side_pusher_gets_faster_and_faster() { let at = |s: f64| go(deck(Motion::Drift { accel: 1.0 }), s, 0.0).0.x; let (a, b) = (at(1.0), at(2.0)); assert!(a > 0.25 && b > a * 2.6, "{a} after one second, {b} after two") }
fn slope_ball() -> Roller { Roller { x: 0.0, z: -20.0, heading: std::f64::consts::PI, muzzle: [0.0, 0.0, 1.5], top: 0.0, speed: 6.0, gain: 0.0, period: 3.0, phase: 0.0, lanes: vec![[0.0, 30.0]], salt: 1 } }
#[test] fn a_rolling_ball_bowls_the_wheel_over() { let mut l = deck(Motion::Still); l.rollers.push(slope_ball()); assert_eq!(go(l, 6.0, 0.0).0.crash, Some(Crash::Ball)) }
#[test] fn a_block_is_crashed_into_and_shelters_from_balls() {
    let block = |z| Block { x: 0.0, z, heading: 0.0, along: 0.5, across: 0.8, base: 0.0, rise: 0.0, h: 0.95, wall: 0.0 }; let mut l = deck(Motion::Still); l.blocks.push(block(-8.0)); assert_eq!(go(l, 6.0, 1.0).0.crash, Some(Crash::Bonk));
    let mut l = deck(Motion::Still); l.blocks.push(block(-3.0)); let mut b = slope_ball(); b.lanes = vec![[0.0, 16.0]]; l.rollers.push(b); assert_eq!(go(l, 9.0, 0.0).0.crash, None);
}
#[test] fn a_bumper_throws_the_wheel_back() { let mut l = deck(Motion::Still); l.bumpers.push(Bumper { x: 0.0, z: -8.0, top: 0.0 }); let (r, all) = go(l, 3.4, 1.0); assert!(all.iter().any(|e| matches!(e, Event::Boing))); assert!(r.z > -8.0, "went through, to {}", r.z) }
#[test] fn a_padded_wall_keeps_the_wheel_in() {
    let mut l = deck(Motion::Still); l.blocks.push(Block { x: 2.0, z: -20.0, heading: 0.0, along: 22.0, across: 0.16, base: 0.0, rise: 0.0, h: 0.62, wall: -1.0 }); let mut r = Ride::new(Arc::new(l)); let mut far = 0.0f64;
    for i in 0..600 { let lean = if i < 200 { (0.10 - r.lean) * 9.0 - 1.3 * r.lean_rate } else { -9.0 * r.lean - 1.3 * r.lean_rate }; r.step(1.0 / 120.0, Input { lean: lean.clamp(-1.0, 1.0), throttle: 0.7, jump: false }); far = far.max(r.x); if r.crash.is_some() { break } } assert!(far > 1.4, "never reached the wall: {far}"); assert!(far < 1.9, "went through, to {far}"); assert!(r.crash.is_none(), "{:?}", r.crash);
}
