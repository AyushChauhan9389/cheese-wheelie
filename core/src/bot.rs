//! Rides a course with the real physics, to prove that it can be finished.
//! It looks a few seconds ahead at several speeds and takes the one that gets furthest without falling.
use crate::{geo::Rng, level::*, physics::*};
use std::sync::Arc;

const DT: f64 = 1.0 / 120.0; const AHEAD: usize = 330; const REPLAN: usize = 24;
const SPEEDS: [f64; 8] = [0.0, 0.5, 1.4, 2.3, 3.1, 3.9, 4.8, FAST]; /* only with a boost: */ const FAST: f64 = 6.4;

#[derive(Debug)]
pub struct Report { pub time: f64, /// distance along the course where it ended, and how long the course is
    pub at: f64, pub length: f64, pub falls: usize, pub finished: bool, /// each fall: the deck it was near, and how; None when it got stuck
    pub trouble: Vec<(&'static str, Option<Crash>)> }

/// Decides what to press at every physics step.
#[derive(Clone)]
pub struct Pilot { /// uses its boost at full speed wherever looking ahead says that it survives it
    pub boost: bool, near: usize, speed: f64, steps: usize, /// hop at the next chance, over a sweeping beam
    hop: bool, /// how far to the right of the route to ride, to dodge rolling cheese
    side: f64 }
impl Pilot {
    pub fn new(ride: &Ride) -> Self { Pilot { boost: false, near: nearest(&ride.level, ride.x, ride.z), speed: 3.0, steps: 0, hop: false, side: 0.0 } }
    pub fn input(&mut self, r: &Ride) -> Input {
        // near a sweeping beam the moment to hop matters, so think more often there
        let beam = r.level.sweepers.iter().any(|q| (q.x - r.x).hypot(q.z - r.z) < q.length + 3.0) || r.level.stones.iter().any(|q| (q.x - r.x).hypot(q.z - r.z) < 5.0);
        if self.steps % if beam { REPLAN / 3 } else { REPLAN } == 0 {
            let hops: &[bool] = if beam { &[true, false] } else { &[false] };
            let close = |x: f64, z: f64| (x - r.x).hypot(z - r.z) < 6.0; let sides: &[f64] = if r.level.surfaces.iter().any(|s| s.width < 2.0 && matches!(s.motion, Motion::Flip { .. }) && close(s.x, s.z)) { &[-1.96, 1.96, 0.0] } else if r.level.gates.iter().any(|q| close(q.x, q.z)) || r.level.stones.iter().any(|q| close(q.x, q.z)) || r.level.cannons.iter().any(|q| (q.x - r.x).hypot(q.z - r.z) < 9.0) || r.level.presses.iter().any(|q| q.side != 0.0 && close(q.x, q.z)) || r.level.rollers.iter().any(|q| (0..VOLLEY).filter_map(|k| q.track(r.t, k)).any(|b| (b[0] - r.x).hypot(b[1] - r.z) < 15.0)) { &[-0.9, 0.9, 0.0] } else { &[0.0] }; // of equals the last one wins, which is to keep calm
            // between swinging logs no single speed may do: dash past one, then stand and wait for the next
            let logs = r.level.pendulums.iter().any(|q| close(q.x, q.z)); let stops: &[bool] = if logs { &[true, false] } else { &[false] };
            (_, self.speed, self.hop, self.side) = stops.iter().flat_map(|&w| sides.iter().map(move |&q| (w, q))).flat_map(|(w, q)| hops.iter().flat_map(move |&h| SPEEDS.map(|s| (s, h, q, w)))).filter(|q| q.0 < FAST || self.boost && (r.boosting || r.boost > 0.3)).map(|(s, h, q, w)| (self.outlook(r, s, h, q, w), s, h, q)).max_by(|a, b| a.0.total_cmp(&b.0)).expect("there are speeds");
        }
        self.steps += 1; self.follow(r)
    }
    fn follow(&mut self, r: &Ride) -> Input {
        let route = &r.level.route; let spot = |s: &Step, t: f64| r.level.spot(s, t); let away = |s: &Step| { let [x, z] = spot(s, r.t); (x - r.x).hypot(z - r.z) };
        while self.near + 1 < route.len() && (self.near + 1..route.len().min(self.near + 5)).any(|i| away(&route[i]) < away(&route[self.near])) { self.near += 1 }
        let here = route[self.near]; let look = here.at + 1.0 + 0.4 * r.v.max(0.0);
        let aim = route[self.near..].iter().find(|s| s.at >= look).unwrap_or(&route[route.len() - 1]);
        let [ax, az] = spot(aim, r.t + (aim.at - here.at) / r.v.max(1.5)); let (ax, az) = (ax + r.heading.cos() * self.side, az + r.heading.sin() * self.side); let e = (ax - r.x).atan2(-(az - r.z)) - r.heading; let e = e.sin().atan2(e.cos());
        // lean that turns at the wanted rate
        let v = r.v.max(0.4); let lean = (3.2 * e * (v * v + 4.41) / (17.25 * v)).atan().clamp(-0.5, 0.5);
        let steer = (9.0 * (lean - r.lean) - 1.3 * r.lean_rate).clamp(-1.0, 1.0);
        let edge = route[self.near..].windows(2).take(4).find(|w| w[1].at - w[0].at > 0.6).map(|w| w[0]);
        // a mousetrap right ahead is hopped so that it is under the middle of the hop
        let trap = r.v > 2.3 && r.level.traps.iter().any(|q| { let (dx, dz) = (q.x - r.x, q.z - r.z); if dx.abs().max(dz.abs()) > 4.0 { return false } let (s, c) = r.heading.sin_cos(); let far = dx * s - dz * c; (dx * c + dz * s).abs() < TRAP_ACROSS + 0.2 && far > 0.0 && far < 0.37 * r.v });
        let jump = r.grounded && (std::mem::take(&mut self.hop) || trap || edge.is_some_and(|s| { let [x, z] = spot(&s, r.t); (x - r.x) * r.heading.sin() - (z - r.z) * r.heading.cos() < 0.12 + r.v * 0.03 }));
        Input { lean: steer, throttle: ((self.speed - r.v) * 3.0).clamp(-1.0, 1.0), jump, boost: self.boost && self.speed == FAST && r.lean.abs() < 0.12 && e.abs() < 0.12 && (r.boosting || r.boost > 0.3) }
    }
    /// How good it is to hold this speed: surviving first, then distance.
    fn outlook(&self, r: &Ride, speed: f64, hop: bool, side: f64, stop: bool) -> f64 {
        let (mut r, mut p) = (r.clone(), Pilot { speed, hop, side, ..self.clone() });
        for i in 0..AHEAD { if stop && i == AHEAD / 2 { p.speed = 0.0 } let input = p.follow(&r); r.step(DT, input); r.events.clear(); if r.done { return 1e6 - i as f64 } if r.crash.is_some() { return i as f64 - 1e6 } }
        r.level.route[p.near].at
    }
}
/// Whether anything close by comes and goes, so that it can be right to stand and wait.
fn waits(l: &Level, x: f64, z: f64) -> bool { let near = |a: f64, b: f64| (a - x).hypot(b - z) < 9.0; l.surfaces.iter().any(|s| matches!(s.motion, Motion::Slide { .. } | Motion::Lift { .. } | Motion::Flip { .. }) && near(s.x, s.z)) || l.turntables.iter().any(|q| near(q.x, q.z)) || l.pendulums.iter().any(|q| near(q.x, q.z)) || l.sweepers.iter().any(|q| near(q.x, q.z)) || l.fans.iter().any(|q| near(q.x, q.z)) || l.presses.iter().any(|q| near(q.x, q.z)) || l.gates.iter().any(|q| near(q.x, q.z)) || l.stones.iter().any(|q| near(q.x, q.z)) || l.cannons.iter().any(|q| near(q.x, q.z)) || l.rollers.iter().any(|q| near(q.x, q.z)) }
fn nearest(l: &Level, x: f64, z: f64) -> usize { let d = |i: &usize| (l.route[*i].x - x).hypot(l.route[*i].z - z); (0..l.route.len()).min_by(|a, b| d(a).total_cmp(&d(b))).unwrap_or(0) }
/// How well the bot's hands follow its decisions: seconds late, how much they shake, and which shakes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hands { pub late: f64, pub shake: f64, pub seed: u32, pub boost: bool }
impl Hands { /// About as good as a practised player: on the original course it falls once or twice and takes 37 to 39 seconds (see examples/hands.rs). Its falls say how hard a course is.
    pub fn human(seed: u32) -> Self { Hands { late: 0.12, shake: 0.30, seed, boost: false } } }
/// Rides from the start, going back to the last checkpoint after a fall or when stuck, as a player would. Gives up after `falls`.
pub fn ride(level: &Arc<Level>, falls: usize) -> Report { ride_with(level, falls, Hands::default()) }
pub fn ride_with(level: &Arc<Level>, falls: usize, hands: Hands) -> Report {
    let late = (hands.late / DT).round() as usize; let mut queue = std::collections::VecDeque::from(vec![Input::default(); late]); let mut rng = Rng::new(hands.seed); let mut wobble = 0.0;
    let start: Vec<usize> = level.checkpoints.iter().map(|p| nearest(level, p.x, p.z)).collect();
    let mut r = Ride::new(level.clone()); let mut p = Pilot::new(&r); p.boost = hands.boost; let (mut fell, mut i) = (0, 0); let mut moved = (0, p.near); let mut trouble = vec![];
    loop {
        queue.push_back(p.input(&r)); let mut input = queue.pop_front().unwrap_or_default();
        if hands.shake > 0.0 { if i % 18 == 0 { wobble = (rng.next() * 2.0 - 1.0) * hands.shake } input.lean = (input.lean + wobble).clamp(-1.0, 1.0) }
        r.step(DT, input); r.events.clear(); i += 1; if p.near > moved.1 { moved = (i, p.near) }
        if r.done { break }
        if r.crash.is_some() || i - moved.0 > 120 * 12 {
            let s = level.route[p.near]; let near = |x: f64, z: f64| (x - s.x).hypot(z - s.z); let id = level.surfaces.iter().map(|d| (near(d.x, d.z), d.id)).chain(level.turntables.iter().map(|d| (near(d.x, d.z), d.id))).min_by(|a, b| a.0.total_cmp(&b.0)).map_or("", |d| d.1); trouble.push((id, r.crash));
            fell += 1; if fell > falls || r.crash.is_none() && !waits(level, r.x, r.z) { break } // standing still with nothing to wait for is a map that cannot be finished
            let cp = start.iter().rposition(|&s| s <= p.near).unwrap_or(0); r.reset(level.checkpoints[cp]); p = Pilot::new(&r); p.boost = hands.boost; moved = (i, p.near); queue.iter_mut().for_each(|q| *q = Input::default());
        }
    }
    Report { time: r.t, at: level.route[p.near].at, length: level.route[level.route.len() - 1].at, falls: fell, finished: r.done, trouble }
}
