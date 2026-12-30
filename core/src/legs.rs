//! What a course is made of from checkpoint to checkpoint, to see whether it keeps bringing something new.
use crate::level::*; use std::collections::{BTreeMap, BTreeSet};

/// From one checkpoint to the next: where it begins and ends, how far it turns and climbs, and each kind of trap with the ground it is on: how many, how wide the deck is, how far apart, and its pace.
pub struct Leg { pub at: f64, pub end: f64, pub turn: f64, pub rise: f64, /// how many decks the traps are spread over
    pub decks: usize, pub trap: bool, pub parts: BTreeMap<String, [f64; 4]> }
/// How far apart two numbers may be, as a share, and still feel the same.
const SAME: f64 = 1.25;
/// Each kind of trap as a player meets it, the family it belongs to, and what there is to do about it. The longer names come first.
const DOES: [(&str, &str, &str); 31] = [("run-up belt", "belt", "take off"), ("belt on", "belt", "get carried"), ("belt back", "belt", "push on"), ("voyage", "ferry", "sail across"), ("barge", "ferry", "stay aboard"), ("ferry", "ferry", "hop on in time"), ("elevator", "lift", "ride up"), ("wave", "lift", "ride the wave"), ("lift", "lift", "hop on in time"), ("long flip", "flip", "dash across"), ("flip tile", "flip", "steer to the safe tile"), ("flip", "flip", "hop on in time"), ("crumbling", "crumbling", "hop on at once"), ("pad", "pad", "bounce"), ("barrel", "barrel", "weave"), ("bumper", "bumper", "weave"), ("crate", "crate", "weave"), ("mousetrap wall", "mousetrap", "hop over"), ("mousetrap", "mousetrap", "weave"), ("gate", "gate", "steer through in time"), ("press", "press", "dash through in time"), ("paw", "paw", "dash through in time"), ("log", "log", "dash through in time"), ("cannon", "cannon", "dodge"), ("gun", "gun", "keep clear of balls"), ("beam", "beam", "hop over"), ("stone", "stone", "hop over"), ("fan", "fan", "lean against it"), ("ice", "ice", "drift"), ("disc", "disc", "ride round"), ("crest", "crest", "leap")];
impl Leg {
    fn kinds(&self) -> impl Iterator<Item = &(&'static str, &'static str, &'static str)> { self.parts.keys().filter(|_| self.trap).filter_map(|k| DOES.iter().find(|d| k.starts_with(d.0))) }
    /// The families of its traps.
    pub fn traps(&self) -> BTreeSet<&str> { self.kinds().map(|d| d.1).collect() }
    /// What there is to do on it: what its traps ask for, or its ground if it has none, and whether that is on a curve or a slope.
    pub fn does(&self) -> BTreeSet<&str> { if self.trap { self.kinds().map(|d| d.2).chain(self.parts.keys().filter_map(|k| k.rsplit_once(' ')).map(|k| k.1).filter(|g| *g != "flat")).collect() } else { self.parts.keys().map(|k| k.as_str()).collect() } }
    /// Nearly the same thing to ride, or its mirror image. Without a trap one curve or plank is as good as another.
    pub fn like(&self, o: &Leg) -> bool { if !self.trap && !o.trap { return self.parts.keys().eq(o.parts.keys()) } (self.turn - o.turn).abs() < 0.45 && (self.rise - o.rise).abs() < 0.4 && self.decks == o.decks && self.parts.len() == o.parts.len() && self.parts.iter().zip(&o.parts).all(|(a, b)| a.0 == b.0 && a.1.iter().zip(b.1).all(|(a, b)| a.max(*b) <= a.min(*b) * SAME)) }
}
fn shape(s: &Surface) -> &'static str { match s.kind { Kind::Arc { rise, .. } => if rise.abs() < 0.3 { "curve" } else { "spiral" }, Kind::Ramp { y0, y1, .. } => if y1 > y0 { "up" } else { "down" }, Kind::Box { .. } => "flat" } }
fn top(s: &Surface) -> f64 { match s.kind { Kind::Arc { top, rise, .. } => top + rise, Kind::Ramp { y1, .. } => y1, Kind::Box { top, .. } => top } }
fn low(s: &Surface) -> f64 { match s.kind { Kind::Ramp { y0, .. } => y0, Kind::Arc { top, .. } | Kind::Box { top, .. } => top } }

pub fn legs(l: &Level) -> Vec<Leg> {
    let place = |x: f64, z: f64| l.route.iter().min_by(|a, b| (a.x - x).hypot(a.z - z).total_cmp(&(b.x - x).hypot(b.z - z))).map_or(0.0, |s| s.at); let end = l.route.last().map_or(0.0, |s| s.at);
    let mid = |s: &Surface| if let Kind::Arc { radius, h0, turn, .. } = s.kind { let h = h0 + turn / 2.0; (s.x - h.cos() * turn.signum() * radius, s.z - h.sin() * turn.signum() * radius) } else { (s.x, s.z) };
    let decks: Vec<(f64, &Surface)> = l.surfaces.iter().map(|s| { let (x, z) = mid(s); (place(x, z), s) }).collect(); let past = |d: &(f64, &Surface), at: f64| (d.0 - at).abs() - d.1.length() / 2.0; let under = |at: f64| *decks.iter().min_by(|a, b| past(a, at).total_cmp(&past(b, at))).expect("there are decks"); let on = |at: f64| under(at).1;
    let mut things: Vec<(String, f64, f64, f64)> = vec![]; let mut add = |what: &str, x: f64, z: f64, pace: f64| { let at = place(x, z); let d = on(at); things.push((format!("{what} {}", shape(d)), at, d.width, pace.abs().max(0.01))) };
    for (_, s) in &decks { let (x, z) = mid(s); let len = if let Kind::Box { length, .. } = s.kind { length } else { 1.0 }; match s.motion { Motion::Still if s.id == "crest" => add("crest", x, z, 1.0), Motion::Still => {}
        Motion::Slide { dir, amp, period, .. } => add(if amp > 4.0 { "barge" } else if amp > 2.0 { "voyage" } else if (dir[0] * s.heading().sin() - dir[1] * s.heading().cos()).abs() > 0.5 { "ferry ahead" } else { "ferry across" }, x, z, period), Motion::Lift { amp, period, .. } => add(if amp > 0.7 { "elevator" } else if len < 2.0 { "wave" } else { "lift" }, x, z, period / amp), Motion::Belt { speed } => add(if speed < 0.0 { "belt back" } else if l.route.windows(2).any(|w| w[1].at - w[0].at > 3.0 && (w[0].at - place(x, z) - len / 2.0).abs() < 1.0) { "run-up belt" } else { "belt on" }, x, z, speed),
        Motion::Crumble { hold } => add("crumbling", x, z, hold / len), Motion::Bounce { .. } => add("pad", x, z, 1.0), Motion::Slip { grip, .. } => add("ice", x, z, grip), Motion::Flip { period, .. } => add(if len > 5.0 { "long flip" } else if s.width < 2.0 { "flip tile" } else { "flip" }, x, z, period) } }
    for q in &l.turntables { add("disc", q.x, q.z, q.omega * q.radius) } for q in &l.pendulums { add("log", q.x, q.z, q.period) } for q in &l.sweepers { add("beam", q.x, q.z, q.omega * q.length) } for q in &l.fans { add("fan", q.x, q.z, q.force) } for q in &l.traps { let row = l.traps.iter().filter(|o| ((o.x - q.x) * q.heading.sin() - (o.z - q.z) * q.heading.cos()).abs() < 0.8 && (o.x - q.x).hypot(o.z - q.z) < 6.0).count() as f64; let full = row * 1.4 > on(place(q.x, q.z)).width; add(if full { "mousetrap wall" } else { "mousetrap" }, q.x, q.z, 1.0) }
    for q in &l.presses { add(if q.side == 0.0 { "press" } else { "paw" }, q.x, q.z, q.period) } for q in &l.gates { add("gate", q.x, q.z, q.period) } for q in &l.stones { add("stone", q.x, q.z, q.period) } for q in &l.bumpers { add("bumper", q.x, q.z, 1.0) } for q in l.blocks.iter().filter(|b| b.wall == 0.0) { add("crate", q.x, q.z, 1.0) }
    for q in &l.rollers { add("gun", q.x, q.z, q.period) } for q in &l.cannons { let (s, c) = q.heading.sin_cos(); add("cannon", q.x + s * q.reach / 2.0, q.z - c * q.reach / 2.0, q.period) } for p in l.posts.iter().filter(|p| p.barrel) { add("barrel", p.pos[0], p.pos[2], 1.0) }
    let starts: Vec<f64> = l.checkpoints.iter().map(|c| place(c.x, c.z)).collect();
    starts.iter().enumerate().map(|(i, &at)| {
        let end = starts.get(i + 1).copied().unwrap_or(end); let inside = |k: f64| k >= at && k < end; let mut parts = BTreeMap::new();
        // a leg without any trap is told by its ground alone
        let mut own: Vec<_> = things.iter().filter(|t| inside(t.1)).cloned().collect(); let trap = !own.is_empty(); if !trap { own = decks.iter().filter(|d| inside(d.0) && !["start", "finish"].contains(&d.1.id)).map(|d| (format!("{} {}", if d.1.id == "step" { "steps" } else if d.1.width < 1.7 { "narrow" } else { "bare" }, shape(d.1)), d.0, d.1.width, 1.0)).collect() }
        for t in &own { let e: &mut [f64; 4] = parts.entry(t.0.clone()).or_default(); e[0] += 1.0; e[1] += t.2; e[3] += t.3 }
        for (k, e) in &mut parts { let n = e[0]; e[1] /= n; e[3] /= n; let at = own.iter().filter(|t| t.0 == *k).map(|t| t.1); let (a, b) = at.fold((f64::MAX, f64::MIN), |r, x| (r.0.min(x), r.1.max(x))); e[2] = 1.0 + (b - a) / n }
        // how the ground turns and climbs under the traps, not on the way to them
        let (from, to) = own.iter().fold((f64::MAX, f64::MIN), |r, t| (r.0.min(t.1), r.1.max(t.1))); let on_it: Vec<_> = decks.iter().filter(|d| d.0 >= under(from).0 && d.0 <= under(to).0).collect(); let turned = |s: &Surface| if let Kind::Arc { turn, .. } = s.kind { turn.abs() } else { 0.0 };
        let (turn, rise) = on_it.first().zip(on_it.last()).map_or((0.0, 0.0), |(a, b)| { let h = b.1.heading() - a.1.heading(); let steps = if on_it.len() > 1 && on_it.iter().all(|d| turned(d.1) == 0.0) { h.sin().atan2(h.cos()).abs() } else { 0.0 }; (on_it.iter().map(|d| turned(d.1)).sum::<f64>() + steps, top(b.1) - low(a.1)) });
        Leg { at, end, turn, rise, decks: decks.iter().filter(|d| inside(d.0) && on_it.iter().any(|o| o.1.id == d.1.id)).count(), trap, parts }
    }).collect()
}
/// How the course develops: where a trap comes back nearly as it was before, or the same plain ground twice in a row, and the longest way without anything new.
pub fn dull(l: &[Leg]) -> (Vec<f64>, f64) {
    let mut again = vec![]; let mut last = 0.0; let mut far = 0.0f64;
    for (i, a) in l.iter().enumerate() { let old = l[..i].iter().any(|b| a.like(b)); if old && a.trap || i > 0 && a.like(&l[i - 1]) { again.push(a.at) } if old { far = far.max(a.end - last) } else { last = a.end } } (again, far)
}
/// How often one trap may come up, how much of the way it may fill together with the decks around it, and how many different things there must be to do. A third of the way is what a trap can fill before belt after belt feels like nothing else; with the decks around it that comes to about this much.
const TIMES: usize = 3; const SHARE: f64 = 0.40; const THINGS: usize = 6;
/// What would make a player say that a map is the same again and again, whatever its numbers are. On `slopes` the trap is everywhere, so there only every slope has to ask for something else.
pub fn faults(l: &[Leg], slopes: bool) -> Vec<String> {
    let mut out = vec![]; let end = l.last().map_or(1.0, |g| g.end); let all: Vec<_> = l.iter().map(Leg::does).collect();
    for trap in l.iter().flat_map(Leg::traps).collect::<BTreeSet<_>>() { let on: Vec<usize> = (0..l.len()).filter(|&i| l[i].traps().contains(trap)).collect(); let share = on.iter().map(|&i| l[i].end - l[i].at).sum::<f64>() / end;
        if on.iter().enumerate().any(|(n, &i)| on[..n].iter().any(|&k| all[k] == all[i])) { out.push(format!("{trap} asks for the same thing twice")) } if slopes { continue }
        if on.len() > TIMES { out.push(format!("{trap} comes up {} times", on.len())) } if share > SHARE { out.push(format!("{trap} fills {:.0}% of it", share * 100.0)) } }
    let things = all.iter().collect::<BTreeSet<_>>().len(); if !slopes && things < THINGS { out.push(format!("only {things} different things to do")) } out
}
/// Everything a map is made of besides its main trap, which is the one that fills most of it.
pub fn support(l: &[Leg]) -> BTreeSet<String> {
    let mut far: BTreeMap<&str, f64> = BTreeMap::new(); for g in l { for t in g.traps() { *far.entry(t).or_default() += g.end - g.at } } let main = far.iter().max_by(|a, b| a.1.total_cmp(b.1)).map(|m| *m.0);
    l.iter().flat_map(|g| if g.trap { g.traps().into_iter().filter(|t| Some(*t) != main).map(String::from).collect::<Vec<_>>() } else { g.parts.keys().cloned().collect() }).collect()
}
