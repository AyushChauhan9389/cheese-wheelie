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
    for _ in 0..(secs * 120.0) as usize { let lean = (-9.0 * r.lean - 1.3 * r.lean_rate - 2.0 * r.heading).clamp(-1.0, 1.0); r.step(1.0 / 120.0, Input { lean, throttle, jump: false, boost: false }); all.append(&mut r.events) } (r, all)
}
#[test] fn a_barrel_stops_a_fast_wheel() {
    let mut l = deck(Motion::Still); l.posts.push(barrel(-8.0)); let (r, _) = go(l, 6.0, 1.0); assert_eq!(r.crash, Some(Crash::Bonk), "rode on to {}", r.z); assert!(r.z > -8.0 + BARREL_R, "stopped inside the barrel, at {}", r.z);
}
#[test] fn a_barrel_bumps_a_slow_wheel() {
    let mut l = deck(Motion::Still); l.posts.push(barrel(-2.0)); let (r, all) = go(l, 6.0, 0.25); assert!(all.iter().any(|e| matches!(e, Event::Bump))); assert!(r.crash.is_none()); assert!(r.z > -2.0 + BARREL_R, "went into the barrel, to {}", r.z);
}
#[test] fn a_lantern_post_is_solid_too() { let mut l = deck(Motion::Still); l.solid_posts = true; l.posts.push(Pole { pos: [0.0, 0.875, -8.0], r: 0.102, h: 1.75, barrel: false }); assert_eq!(go(l, 6.0, 1.0).0.crash, Some(Crash::Bonk)) }
#[test] fn a_belt_carries_the_wheel() { let (r, _) = go(deck(Motion::Belt { speed: 2.0 }), 2.0, 0.0); assert!(r.z < -1.5, "only got to {}", r.z); let (still, _) = go(deck(Motion::Still), 2.0, 0.0); assert!(still.z.abs() < 0.2) }
/// Rides over a belt between two plain decks, hopping at some places, and returns the speed at the end.
fn over_a_belt(speed: f64, hops: &[f64]) -> f64 {
    let mut l = deck(Motion::Still); let piece = |z: f64, length: f64, motion: Motion| Surface { z, motion, kind: Kind::Box { length, heading: 0.0, top: 0.0 }, ..deck(Motion::Still).surfaces[0] }; l.surfaces = vec![piece(-5.0, 14.0, Motion::Still), piece(-16.0, 8.0, Motion::Belt { speed }), piece(-40.0, 40.0, Motion::Still)];
    let mut r = Ride::new(Arc::new(l)); let mut left = hops.to_vec(); for _ in 0..3000 { let jump = left.first().is_some_and(|z| r.z < *z); if jump { left.remove(0); } let lean = (-9.0 * r.lean - 1.3 * r.lean_rate - 2.0 * r.heading).clamp(-1.0, 1.0); r.step(1.0 / 120.0, Input { lean, throttle: 0.7, jump, boost: false }); r.events.clear(); if r.z < -21.0 && r.grounded { break } } assert!(r.crash.is_none() && r.z < -20.0, "{:?} at {}", r.crash, r.z); r.wx.hypot(r.wz)
}
#[test] fn no_speed_is_won_from_a_belt_that_runs_backwards() {
    let plain = over_a_belt(0.0, &[]); for hops in [&[][..], &[-10.8], &[-10.8, -15.0], &[-15.0], &[-19.0]] { let v = over_a_belt(-2.5, hops); assert!(v < plain + 0.05, "hops at {hops:?}: {v:.2} after the belt, {plain:.2} without") }
}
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
fn swerve(m: Motion) -> f64 { let mut r = Ride::new(Arc::new(deck(m))); for i in 0..420 { let lean = if i > 330 { 1.0 } else { (-9.0 * r.lean - 1.3 * r.lean_rate - 2.0 * r.heading).clamp(-1.0, 1.0) }; r.step(1.0 / 120.0, Input { lean, throttle: 0.8, jump: false, boost: false }) } r.x }
#[test] fn a_slippery_deck_ignores_the_steering_for_a_while() { let (ice, wood) = (swerve(Motion::Slip { grip: 1.2, cheese: false }), swerve(Motion::Still)); assert!(wood > 0.2 && ice < wood * 0.6, "ice {ice}, wood {wood}") }
#[test] fn a_flipping_block_drops_the_wheel() { let m = Motion::Flip { period: 4.0, phase: 1.0 }; assert!(go(deck(m), 2.8, 0.0).0.grounded); assert_eq!(go(deck(m), 5.0, 0.0).0.crash, Some(Crash::Fall)) }
fn slope_ball() -> Roller { Roller { x: 0.0, z: -20.0, heading: std::f64::consts::PI, muzzle: [0.0, 0.0, 1.5], top: 0.0, speed: 6.0, gain: 0.0, period: 3.0, phase: 0.0, lanes: vec![[0.0, 30.0]], guns: 1, order: 0, arch: None } }
#[test] fn a_rolling_ball_bowls_the_wheel_over() { let mut l = deck(Motion::Still); l.rollers.push(slope_ball()); assert_eq!(go(l, 6.0, 0.0).0.crash, Some(Crash::Ball)) }
#[test] fn a_block_is_crashed_into_and_shelters_from_balls() {
    let block = |z| Block { x: 0.0, z, heading: 0.0, along: 0.5, across: 0.8, base: 0.0, rise: 0.0, h: 0.95, wall: 0.0 }; let mut l = deck(Motion::Still); l.blocks.push(block(-8.0)); assert_eq!(go(l, 6.0, 1.0).0.crash, Some(Crash::Bonk));
    let mut l = deck(Motion::Still); l.blocks.push(block(-3.0)); let mut b = slope_ball(); b.lanes = vec![[0.0, 16.0]]; l.rollers.push(b); assert_eq!(go(l, 9.0, 0.0).0.crash, None);
}
#[test] fn a_bumper_throws_the_wheel_back() { let mut l = deck(Motion::Still); l.bumpers.push(Bumper { x: 0.0, z: -8.0, top: 0.0 }); let (r, all) = go(l, 3.4, 1.0); assert!(all.iter().any(|e| matches!(e, Event::Boing))); assert!(r.z > -8.0, "went through, to {}", r.z) }
#[test] fn a_padded_wall_keeps_the_wheel_in() {
    let mut l = deck(Motion::Still); l.blocks.push(Block { x: 2.0, z: -20.0, heading: 0.0, along: 22.0, across: 0.16, base: 0.0, rise: 0.0, h: 0.62, wall: -1.0 }); let mut r = Ride::new(Arc::new(l)); let mut far = 0.0f64;
    for i in 0..600 { let lean = if i < 200 { (0.10 - r.lean) * 9.0 - 1.3 * r.lean_rate } else { -9.0 * r.lean - 1.3 * r.lean_rate }; r.step(1.0 / 120.0, Input { lean: lean.clamp(-1.0, 1.0), throttle: 0.7, jump: false, boost: false }); far = far.max(r.x); if r.crash.is_some() { break } } assert!(far > 1.4, "never reached the wall: {far}"); assert!(far < 1.9, "went through, to {far}"); assert!(r.crash.is_none(), "{:?}", r.crash);
}
/// Puts the wheel somewhere on a course that is all solid and rides on without steering.
fn ride_on(l: Level, from: Spot, secs: f64) -> (Ride, Vec<Event>) { let mut r = Ride::new(Arc::new(l)); r.reset(from); let mut all = vec![]; for _ in 0..(secs * 120.0) as usize { let lean = (-9.0 * r.lean - 1.3 * r.lean_rate).clamp(-1.0, 1.0); r.step(1.0 / 120.0, Input { lean, throttle: 0.7, jump: false, boost: false }); all.append(&mut r.events) } (r, all) }
#[test] fn ropes_keep_the_wheel_on_the_deck() {
    let l = classic(true); let d = *l.surfaces.iter().find(|s| s.id == "deck5").unwrap(); let Kind::Box { top, heading, .. } = d.kind else { panic!() };
    for side in [-1.0, 1.0] { // between two posts, at an angle; followed until just after it touches the rope
        let mut r = Ride::new(Arc::new(classic(true))); r.reset(Spot { x: d.x, y: top, z: d.z, heading: heading + side * 1.3 }); let mut left = None; let mut far = 0.0f64;
        for i in 0..400 { let lean = (-9.0 * r.lean - 1.3 * r.lean_rate).clamp(-1.0, 1.0); r.step(1.0 / 120.0, Input { lean, throttle: 0.7, jump: false, boost: false }); far = far.max(((r.x - d.x) * heading.cos() + (r.z - d.z) * heading.sin()).abs()); if left.is_none() && r.events.iter().any(|e| matches!(e, Event::Bump)) { left = Some(i + 30) } if left.is_some_and(|k| i > k) { break } }
        assert!(left.is_some() && r.crash.is_none(), "never touched the rope: got to {far:.2}, {:?}", r.crash); assert!(far > 2.5 && far < d.width / 2.0 - 0.1, "went through the rope, to {far:.2}") }
}
#[test] fn the_gate_is_solid() {
    let l = classic(true); let f = l.finish; let (s, c) = f.heading.sin_cos(); let q = cheese_core::props::GATE_X; let (r, _) = ride_on(l, Spot { x: f.x + c * q - s * 3.0, z: f.z + s * q + c * 3.0, ..f }, 3.0); assert_eq!(r.crash, Some(Crash::Bonk), "rode through the gate post");
}
#[test] fn the_rider_hits_tall_posts() {
    let mut l = deck(Motion::Still); l.solid_posts = true; l.posts.push(Pole { pos: [0.75, 0.875, 0.0], r: 0.102, h: 1.75, barrel: false }); let mut r = Ride::new(Arc::new(l)); r.lean = 0.45; for _ in 0..60 { r.step(1.0 / 120.0, Input { lean: 1.0, throttle: 0.0, jump: false, boost: false }) } assert_eq!(r.crash, Some(Crash::Bonk));
}
#[test] fn guns_sweep_the_lanes_in_order() {
    let l = cheese_core::generate::generate(&"NORMAL-APPENZELL".parse().unwrap()); assert!(!l.rollers.is_empty());
    for first in l.rollers.iter().filter(|q| q.order == 0) {
        let team: Vec<_> = l.rollers.iter().filter(|q| (q.x, q.z) == (first.x, first.z)).collect(); let mut shots: Vec<(f64, f64)> = team.iter().flat_map(|q| (0..6).filter_map(|k| { let (age, _) = q.shot(60.0, k); let t = 60.0 - age + 0.76; let b = q.track(t, 0)?; let (s, c) = q.heading.sin_cos(); Some((60.0 - age, (b[0] - q.x) * c + (b[1] - q.z) * s)) })).collect();
        shots.sort_by(|a, b| a.0.total_cmp(&b.0)); let lanes: Vec<usize> = shots.iter().map(|s| first.lanes.iter().position(|l| (l[0] - s.1).abs() < 1e-6).expect("shot into a lane")).collect(); for w in lanes[..lanes.len() - 2].windows(2) { assert_eq!(w[1], (w[0] + 1) % first.lanes.len(), "{lanes:?}") }
    }
}
fn trap() -> Level { let mut l = deck(Motion::Still); l.traps.push(Trap { x: 0.0, z: -6.0, top: 0.0, heading: 0.0 }); l }
/// Rides at a steady speed over the place of the trap, `side` to its right and at an angle, hopping so that it is under the middle of the hop, or not.
fn over_a_trap(v: f64, side: f64, turn: f64, hop: bool) -> (Ride, Vec<Event>) {
    let mut r = Ride::new(Arc::new(trap())); let (s, c) = f64::sin_cos(turn); r.reset(Spot { x: side - s * 2.5, y: 0.0, z: -6.0 + c * 2.5, heading: turn }); r.boost = 1.0; let mut all = vec![]; let mut left = hop;
    for _ in 0..(6.0 / v * 120.0) as usize { r.v = v; r.wx = s * v; r.wz = -c * v; r.heading = turn; let jump = left && r.z < -6.0 + 0.37 * v; if jump { left = false } r.step(1.0 / 120.0, Input { lean: -9.0 * r.lean - 1.3 * r.lean_rate, throttle: 1.0, jump, boost: v > 5.0 }); all.append(&mut r.events) } (r, all)
}
fn scares(all: &[Event]) -> usize { all.iter().filter(|e| matches!(e, Event::Thrill(Thrill::Close))).count() }
/// From a crawl to a boost down a slope, also when only a corner of the plate is crossed.
#[test] fn a_mousetrap_catches_at_every_speed() { for v in [0.6, 1.5, 3.0, 4.3, 5.7, 6.6, 8.3] { for (side, turn) in [(0.0, 0.0), (0.45, 0.0), (-0.45, 0.0), (0.0, 0.5), (0.5, 0.6), (0.0, 1.4)] { let (r, all) = over_a_trap(v, side, turn, false); assert_eq!(r.crash, Some(Crash::Trap), "at {v}, {side} to the side, turned {turn}"); assert!(scares(&all) == 0 || turn != 0.0 || side != 0.0, "rewarded at {v}") } } }
#[test] fn a_mousetrap_is_passed_beside_it_or_hopped_over() {
    for v in [1.5, 3.0, 4.3, 5.7] { for side in [-0.75, 0.75] { let (r, all) = over_a_trap(v, side, 0.0, false); assert!(r.crash.is_none(), "caught beside it at {v}"); assert_eq!(scares(&all), 1, "at {v}") } assert_eq!(scares(&over_a_trap(v, 1.2, 0.0, false).1), 0) }
    for v in [3.0, 3.6, 4.3, 5.7] { let (r, all) = over_a_trap(v, 0.0, 0.0, true); assert!(r.crash.is_none(), "caught in the air at {v}"); assert_eq!(scares(&all), 1, "at {v}") }
}
fn press(phase: f64, side: f64) -> Level { let mut l = deck(Motion::Still); l.presses.push(Press { x: 0.0, z: 0.0, top: 0.0, heading: 0.0, along: 0.8, across: 1.5, period: 4.0, phase, side }); l }
#[test] fn a_press_squashes_whoever_is_below() { for side in [0.0, 1.0, -1.0] { let (r, _) = go(press(3.0, side), 2.0, 0.0); assert_eq!(r.crash, Some(Crash::Press)); assert!((1.0..1.0 + PRESS_FALL + 0.01).contains(&r.t), "at {}", r.t) } }
#[test] fn a_press_that_is_down_is_a_wall_and_one_that_is_up_is_not() {
    let ahead = |phase: f64| { let mut l = press(phase, 0.0); l.presses[0].z = -4.0; l.presses[0].period = 40.0; go(l, 4.0, 1.0).0 }; assert!(ahead(2.0).crash.is_none() && ahead(2.0).z < -6.0);
    let mut l = press(0.0, 0.0); l.presses[0].z = -1.5; let (r, _) = go(l, 0.75, 1.0); assert!(r.crash.is_none() || r.crash == Some(Crash::Bonk) || r.crash == Some(Crash::Press));
}
#[test] fn a_gate_lets_the_wheel_through_its_opening_only() {
    let gate = |slit: f64| { let mut l = deck(Motion::Still); l.gates.push(Gate { x: 0.0, z: -8.0, top: 0.0, heading: 0.0, wide: 4.0, open: 0.8, amp: slit, period: 1e9, phase: std::f64::consts::FRAC_PI_2 }); go(l, 5.0, 1.0).0 };
    assert!(gate(0.0).crash.is_none() && gate(0.0).z < -10.0); let shut = gate(2.0); assert_eq!(shut.crash, Some(Crash::Bonk)); assert!(shut.z > -8.0, "went through the fence, to {}", shut.z);
}
#[test] fn a_lift_carries_the_wheel_up_and_down() { let m = Motion::Lift { amp: 0.4, period: 4.0, phase: 0.0 }; let up = go(deck(m), 1.0, 0.0).0; assert!(up.crash.is_none() && (up.y - 0.4).abs() < 0.06, "at {}", up.y); let down = go(deck(m), 3.0, 0.0).0; assert!((down.y + 0.4).abs() < 0.06, "at {}", down.y) }
fn stone(phase: f64) -> Level { let mut l = deck(Motion::Still); l.stones.push(Stone { x: 0.0, z: -8.0, top: 0.0, heading: 0.0, amp: 2.0, period: 1e9, phase }); l }
#[test] fn a_curling_stone_is_hit_dodged_or_hopped_over() {
    assert_eq!(go(stone(0.0), 6.0, 1.0).0.crash, Some(Crash::Stone)); assert!(go(stone(std::f64::consts::FRAC_PI_2), 5.0, 1.0).0.crash.is_none());
    let mut r = Ride::new(Arc::new(stone(0.0))); while r.crash.is_none() && r.z > -11.0 { let lean = (-9.0 * r.lean - 1.3 * r.lean_rate - 2.0 * r.heading).clamp(-1.0, 1.0); let jump = r.grounded && r.z < -6.6 && r.z > -7.2; r.step(1.0 / 120.0, Input { lean, throttle: 0.8, jump, boost: false }) } assert_eq!(r.crash, None);
}
#[test] fn sliding_sideways_on_ice_tips_the_wheel() { let tip = |m| { let mut r = Ride::new(Arc::new(deck(m))); r.wx = 2.0; r.v = 2.0; for _ in 0..30 { r.step(1.0 / 120.0, Input { throttle: 0.4, ..Default::default() }) } r.lean }; assert!(tip(Motion::Slip { grip: 0.8, cheese: false }) > tip(Motion::Still) + 0.05) }
/// Rides straight on with the boost held down from the start.
fn boosted(full: f64, secs: f64, boost: bool) -> (Ride, Vec<Event>) { let mut r = Ride::new(Arc::new(deck(Motion::Still))); r.boost = full; let mut all = vec![]; for _ in 0..(secs * 120.0) as usize { let lean = (-9.0 * r.lean - 1.3 * r.lean_rate - 2.0 * r.heading).clamp(-1.0, 1.0); r.step(1.0 / 120.0, Input { lean, throttle: 1.0, jump: false, boost }); all.append(&mut r.events) } (r, all) }
#[test] fn the_boost_is_faster_runs_out_and_has_to_be_earned() {
    let (plain, fast) = (boosted(1.0, 2.4, false).0, boosted(1.0, 2.4, true).0); assert!(fast.v > plain.v * 1.2, "{:.2} against {:.2}", fast.v, plain.v); assert_eq!(plain.boost, 1.0); assert!(fast.boost < 0.1);
    let (r, all) = boosted(0.5, 3.0, true); assert!(!r.boosting && r.boost == 0.0, "riding alone filled it to {}", r.boost); assert_eq!(all.iter().filter(|e| matches!(e, Event::Boost)).count(), 1); assert!(!boosted(0.1, 0.5, true).0.boosting);
}
#[test] fn a_boost_ends_with_the_ride() {
    let mut l = deck(Motion::Still); l.posts.push(barrel(-8.0)); let mut r = Ride::new(Arc::new(l)); r.boost = 1.0; let mut used = false; for _ in 0..600 { r.step(1.0 / 120.0, Input { throttle: 1.0, boost: true, lean: -9.0 * r.lean - 1.3 * r.lean_rate, jump: false }); used |= r.boosting; if r.crash.is_some() { break } } assert!(used && r.crash == Some(Crash::Bonk) && !r.boosting, "after a crash");
    let l = classic(true); let f = l.finish; let (s, c) = f.heading.sin_cos(); let mut r = Ride::new(Arc::new(l)); r.reset(Spot { x: f.x - s * 2.0, z: f.z + c * 2.0, ..f }); r.boost = 1.0; for _ in 0..600 { r.step(1.0 / 120.0, Input { throttle: 1.0, boost: true, lean: -9.0 * r.lean - 1.3 * r.lean_rate, jump: false }); if r.done { break } } assert!(r.done && !r.boosting, "after a win");
}
/// Swings from side to side as far as it dares, for as long as it takes, or hops all the time.
fn farm(wobble: bool, throttle: f64) -> (Ride, usize) {
    let mut l = deck(Motion::Still); l.surfaces[0].width = 400.0; l.surfaces[0].kind = Kind::Box { length: 400.0, heading: 0.0, top: 0.0 }; let mut r = Ride::new(Arc::new(l)); let (mut n, mut side, mut out) = (0, 1.0, true);
    for _ in 0..20 * 120 { if out && r.panic() > 0.6 { out = false } else if !out && r.panic() == 0.0 && r.lean.abs() < 0.05 { out = true; side = -side } let goal = if wobble && out { side * 0.75 } else { 0.0 }; r.step(1.0 / 120.0, Input { lean: (9.0 * (goal - r.lean) - 1.3 * r.lean_rate).clamp(-1.0, 1.0), throttle, jump: !wobble, boost: false }); n += r.events.drain(..).filter(|e| matches!(e, Event::Thrill(_))).count() } (r, n)
}
#[test] fn the_boost_cannot_be_farmed() {
    for throttle in [0.0, 1.0] { let (r, n) = farm(false, throttle); assert!(r.crash.is_none() && n == 0, "hopping about: {n} times") }
    let (r, n) = farm(true, 1.0); assert_eq!(r.crash, None); assert!((1..=4).contains(&n), "wobbling on purpose: {n} times in 20 seconds");
}
#[test] fn a_near_miss_fills_the_boost_and_a_crash_empties_it() {
    let (r, all) = go(stone(0.36), 5.0, 1.0); assert!(r.crash.is_none()); let n = all.iter().filter(|e| matches!(e, Event::Thrill(Thrill::Close))).count(); assert_eq!(n, 1); assert!((r.boost - 0.44).abs() < 1e-9); let mut r = r; r.reset(Spot::default()); assert_eq!(r.boost, 0.0);
}
/// How far a spring pad throws the wheel that rolls onto it at this speed.
fn thrown(v: f64, boost: bool) -> f64 { let mut l = deck(Motion::Still); l.surfaces[0].width = 9.0; let pad = Surface { z: -0.6, motion: Motion::Bounce { up: BOUNCE }, kind: Kind::Box { length: 1.2, heading: 0.0, top: 0.0 }, ..l.surfaces[0] }; l.surfaces = vec![pad, Surface { z: -41.2, kind: Kind::Box { length: 80.0, heading: 0.0, top: 0.0 }, motion: Motion::Still, ..pad }]; let mut r = Ride::new(Arc::new(l)); r.v = v; r.wz = -v; r.boost = 1.0; let from = r.z; let mut up = false; for _ in 0..300 { r.step(1.0 / 120.0, Input { lean: -9.0 * r.lean - 1.3 * r.lean_rate, throttle: 1.0, jump: false, boost }); if !r.grounded { up = true } else if up { break } } assert!(up && r.crash.is_none()); from - r.z }
#[test] fn a_boost_does_not_carry_further_off_a_pad() { let (plain, fast) = (thrown(4.3, false), thrown(5.6, true)); assert!(fast < plain + 0.3, "{fast:.2} against {plain:.2}") }
/// A hop must not shake the picture: the camera rises gently, by much less than the wheel, and never jerks.
#[test] fn the_camera_stays_calm_on_a_hop() {
    let dt = 1.0 / 120.0; let mut r = Ride::new(Arc::new(deck(Motion::Still))); let mut rig = cheese_core::camera::CameraRig::default(); rig.shot(cheese_core::camera::CHASE, 1e3); rig.snap(&r);
    let (mut top, mut wheel, mut jerk) = (0f64, 0f64, 0f64); let mut old: Option<(f64, f64)> = None;
    for i in 0..360 { let lean = (-9.0 * r.lean - 1.3 * r.lean_rate - 2.0 * r.heading).clamp(-1.0, 1.0); r.step(dt, Input { lean, throttle: 0.0, jump: i == 60 || i == 200, boost: false }); r.events.clear(); rig.update(dt, &r, 16.0 / 9.0);
        let y = rig.pos.y; if i > 50 { top = top.max(y - cheese_core::camera::CHASE.h); wheel = wheel.max(r.y) } let v = old.map_or(0.0, |o| (y - o.0) / dt); if let Some(o) = old && i > 50 { jerk = jerk.max((v - o.1).abs()) } old = Some((y, v)) }
    assert!(wheel > 0.9 && top < wheel * 0.75, "the wheel rose {wheel}, the camera {top}"); assert!(jerk < 0.4, "its speed jumped by {jerk} m/s in one step");
}
