//! Random courses. The same code always gives the same course, so a code is all that needs sharing.
use crate::{geo::Rng, level::*};
use std::{f64::consts::PI, fmt, str::FromStr};

/// Part of every map's random seed. Raise it when a change here alters existing maps.
pub const VERSION: u32 = 8;
pub const SEED_MAX: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Difficulty { Easy, #[default] Normal, Hard }
impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];
    pub fn name(self) -> &'static str { match self { Difficulty::Easy => "Easy", Difficulty::Normal => "Normal", Difficulty::Hard => "Hard" } }
}

/// What a player types or shares, such as `HARD-K7QF2M`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MapCode { pub difficulty: Difficulty, seed: String }
impl MapCode {
    /// Letters and digits only, in any case. None when nothing usable is left or it is too long.
    pub fn new(difficulty: Difficulty, seed: &str) -> Option<Self> {
        let seed = seed.trim().to_ascii_uppercase();
        ((1..=SEED_MAX).contains(&seed.len()) && seed.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(MapCode { difficulty, seed })
    }
    /// A six-character code without look-alikes such as 0 and O.
    pub fn random(difficulty: Difficulty, entropy: u64) -> Self {
        const LETTERS: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ"; let mut n = entropy;
        let seed = (0..6).map(|_| { let c = LETTERS[(n % LETTERS.len() as u64) as usize]; n /= LETTERS.len() as u64; c as char }).collect();
        MapCode { difficulty, seed }
    }
    pub fn seed(&self) -> &str { &self.seed }
}
impl fmt::Display for MapCode { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{}-{}", self.difficulty.name().to_ascii_uppercase(), self.seed) } }
impl FromStr for MapCode {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        let (d, seed) = s.trim().split_once('-').ok_or(())?;
        let d = Difficulty::ALL.into_iter().find(|x| x.name().eq_ignore_ascii_case(d)).ok_or(())?;
        MapCode::new(d, seed).ok_or(())
    }
}

/// From the start of a course to its end, each of these moves from the first number to the second.
/// The numbers were set by how often a practised rider falls (see examples/ride.rs); change them only with that at hand.
struct Tuning { twists: usize, rest: [f64; 2], gap: [f64; 2], width: f64, plank: [f64; 2], spin: [f64; 2], logs: usize, period: [f64; 2],
    slide: [f64; 2], slide_period: [f64; 2], hold: [f64; 2], sweep: [f64; 2], bounce_gap: [f64; 2], belt: [f64; 2], barrel_gap: f64, wind: [f64; 2],
    grip: [f64; 2], flip: [f64; 2], cannons: usize, shot: [f64; 2], reload: [f64; 2], /// seconds between slams, how far a gate's opening is wide and how long it takes, and how far lifts go
    slam: [f64; 2], open: f64, gate: [f64; 2], lift: [f64; 2] }
fn tuning(d: Difficulty) -> Tuning {
    match d {
        Difficulty::Easy => Tuning { twists: 1, rest: [4.4, 3.8], gap: [1.1, 1.5], width: 1.0, plank: [1.5, 1.2], spin: [0.28, 0.42], logs: 2, period: [3.6, 3.0],
            slide: [1.0, 1.4], slide_period: [5.4, 4.8], hold: [1.5, 1.25], sweep: [1.15, 1.35], bounce_gap: [2.4, 2.7], belt: [1.5, 1.9], barrel_gap: 4.2, wind: [2.8, 3.6],
            grip: [1.25, 1.05], flip: [5.4, 4.8], cannons: 2, shot: [5.5, 6.2], reload: [3.7, 3.2], slam: [4.6, 4.0], open: 0.92, gate: [6.0, 5.2], lift: [0.34, 0.44] },
        Difficulty::Normal => Tuning { twists: 2, rest: [4.2, 3.6], gap: [1.4, 1.85], width: 0.79, plank: [1.08, 0.90], spin: [0.43, 0.58], logs: 4, period: [3.1, 2.5],
            slide: [1.3, 1.65], slide_period: [4.7, 4.1], hold: [1.22, 1.04], sweep: [1.4, 1.65], bounce_gap: [2.6, 2.9], belt: [1.8, 2.3], barrel_gap: 3.7, wind: [3.0, 3.9],
            grip: [1.0, 0.82], flip: [4.7, 4.1], cannons: 2, shot: [6.5, 7.5], reload: [2.9, 2.5], slam: [3.8, 3.2], open: 0.80, gate: [5.2, 4.4], lift: [0.44, 0.54] },
        Difficulty::Hard => Tuning { twists: 3, rest: [4.0, 3.4], gap: [1.55, 2.0], width: 0.70, plank: [0.90, 0.74], spin: [0.50, 0.66], logs: 5, period: [2.7, 2.2],
            slide: [1.45, 1.75], slide_period: [4.5, 4.0], hold: [1.05, 0.88], sweep: [1.65, 1.9], bounce_gap: [2.75, 2.95], belt: [2.2, 2.7], barrel_gap: 3.3, wind: [3.8, 4.8],
            grip: [0.82, 0.66], flip: [4.1, 3.6], cannons: 3, shot: [7.5, 8.8], reload: [2.5, 2.1], slam: [3.2, 2.7], open: 0.72, gate: [4.5, 3.8], lift: [0.52, 0.64] },
    }
}
/// Length of a spring pad. It throws on first touch, so the jump has to cross the pad as well as the gap.
const PAD: f64 = 1.2;
/// Upward speed off a spring pad.
pub const BOUNCE: f64 = 10.0;
#[derive(Clone, Copy, Debug, PartialEq)]
enum Twist { Wind, Gunfire, Barrels }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Section { Hops, Plank, Zigzag, Discs, Ramp, Logs, Ferry, Crumble, Sweep, Bounce, Belt, Slalom, Fan, Cannon, Ice, Flip, Bend, SBend, Stairs, Hump, Climb, Traps, Paws, Press, Gates, Lifts }

/// How a section is laid, so that a trap which comes back is a different one to ride: how far it turns (radians, to either side) and climbs, how many of the trap there are (0: as many as usual), and which of its patterns it has.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lay { turn: f64, rise: f64, n: usize, way: u8 }
const PLAIN: Lay = Lay { turn: 0.0, rise: 0.0, n: 0, way: 0 };
impl Lay {
    const fn turn(self, turn: f64) -> Lay { Lay { turn, ..self } } const fn rise(self, rise: f64) -> Lay { Lay { rise, ..self } }
    const fn n(self, n: usize) -> Lay { Lay { n, ..self } }
}
const fn way(way: u8) -> Lay { Lay { way, ..PLAIN } }
type Beat = (Section, Lay, Option<Twist>);

/// Three livelier obstacles are met one at a time, with something plain and a shape in between; then they come back, laid in another way, faster and combined with something else.
fn cast(r: &mut Rng, t: &Tuning) -> Vec<Beat> {
    use Section::*;
    let mut lively = vec![Traps, Paws, Press, Gates, Lifts, Ferry, Crumble, Sweep, Bounce, Belt, Slalom, Fan, Cannon, Ice, Flip, Discs, Logs];
    let mut plain = vec![Hops, Plank, Zigzag, Ramp]; let mut shapes = vec![Bend, SBend, Stairs, Hump, Climb];
    for bag in [&mut lively, &mut plain, &mut shapes] { shuffle(r, bag) }
    let mut between = [plain[0], shapes[0]]; shuffle(r, &mut between);
    let mut out: Vec<Beat> = [lively[0], between[0], lively[1], between[1], lively[2]].map(|s| (s, PLAIN, None)).to_vec();
    for &s in &lively[..t.twists] {
        let fits: &[Twist] = match s { Ferry | Crumble | Flip | Bounce | Lifts => &[Twist::Wind], /* not Discs: turning and blown sideways at once is a lottery */ Slalom | Belt => &[Twist::Wind, Twist::Gunfire], Ice => &[Twist::Wind, Twist::Gunfire, Twist::Barrels], Fan => &[Twist::Gunfire, Twist::Barrels], Cannon => &[Twist::Wind], _ => &[] };
        out.push(if fits.is_empty() { let ways = returns(s); (s, ways[pick(r, ways.len())], None) } else { (s, PLAIN, Some(fits[pick(r, fits.len())])) })
    } out
}
/// The ways in which a trap can come back on a mixed course.
fn returns(s: Section) -> Vec<Lay> {
    use Section::*; match s { Traps => vec![way(1), PLAIN.turn(1.3), way(2)], Paws => vec![way(1), PLAIN.turn(1.2), way(2)], Press => vec![PLAIN.turn(1.0), way(2)], Gates => vec![PLAIN.turn(1.1), PLAIN.rise(-1.2)], Sweep => vec![way(1)], Discs => vec![way(1), way(2)], Logs => vec![PLAIN.turn(1.1), PLAIN.rise(1.0)], _ => vec![PLAIN] }
}
fn look(r: &mut Rng) -> Look {
    use Mood::*; let mood = [Day, Day, Dawn, Sunset, Sunset, Overcast, Night][pick(r, 7)];
    let k = pick(r, 6); let paint = [[0.80, 0.785, 0.74], [0.72, 0.13, 0.09], [0.08, 0.42, 0.45], [0.88, 0.58, 0.10], [0.13, 0.24, 0.50], [0.30, 0.50, 0.22]][k];
    let wood = [[1.0; 3], [0.62, 0.52, 0.47], [1.12, 1.14, 1.16], [1.08, 0.80, 0.68], [0.80, 0.86, 0.90]][pick(r, 5)]; let floor = [[0.10, 0.45, 0.58], [0.92, 0.62, 0.22], [0.90, 0.42, 0.30], [0.16, 0.38, 0.62], [0.93, 0.66, 0.24], [0.80, 0.52, 0.62]][k]; Look { mood, paint, wood, floor }
}

/// How a kind of place looks: sky, paint, boards and slopes.
struct Theme { mood: Mood, paint: [f64; 3], wood: [f64; 3], floor: [f64; 3] }
fn theme(p: Plan) -> Theme {
    use Mood::*; let t = |mood, paint, wood, floor| Theme { mood, paint, wood, floor };
    const PLAIN: [f64; 3] = [1.0; 3]; const DARK: [f64; 3] = [0.62, 0.52, 0.47]; const PALE: [f64; 3] = [1.12, 1.14, 1.16]; const WARM: [f64; 3] = [1.08, 0.80, 0.68]; const COLD: [f64; 3] = [0.78, 0.86, 0.94];
    match p {
        Plan::Trail => t(Day, [0.80, 0.785, 0.74], PLAIN, [0.10, 0.45, 0.58]),
        Plan::Climb => t(Sunset, [0.13, 0.24, 0.50], WARM, [0.93, 0.66, 0.24]),
        Plan::Rush => t(Dawn, [0.88, 0.40, 0.08], WARM, [0.92, 0.62, 0.22]),
        Plan::Pinball => t(Night, [0.62, 0.08, 0.42], COLD, [0.16, 0.14, 0.42]),
        Plan::Belts => t(Day, [0.90, 0.62, 0.06], PALE, [0.30, 0.32, 0.36]),
        Plan::Ice => t(Overcast, [0.36, 0.66, 0.86], PALE, [0.70, 0.86, 0.95]),
        Plan::Bounce => t(Day, [0.86, 0.22, 0.46], PALE, [0.95, 0.55, 0.70]),
        Plan::Coaster => t(Sunset, [0.74, 0.10, 0.08], PLAIN, [0.95, 0.75, 0.20]),
        Plan::Ferries => t(Dawn, [0.24, 0.60, 0.62], PALE, [0.62, 0.80, 0.84]),
        Plan::Wind => t(Overcast, [0.80, 0.785, 0.74], COLD, [0.50, 0.60, 0.66]),
        Plan::Cats => t(Night, [0.92, 0.50, 0.10], WARM, [0.60, 0.30, 0.12]),
        Plan::Traps => t(Dawn, [0.42, 0.30, 0.18], DARK, [0.55, 0.40, 0.26]),
        Plan::Clock => t(Sunset, [0.62, 0.44, 0.14], DARK, [0.50, 0.38, 0.16]),
        Plan::Crumble => t(Overcast, [0.36, 0.34, 0.32], DARK, [0.46, 0.42, 0.38]),
        Plan::Logs => t(Day, [0.20, 0.42, 0.16], WARM, [0.40, 0.52, 0.24]),
        Plan::Press => t(Night, [0.78, 0.10, 0.06], DARK, [0.34, 0.34, 0.38]),
        Plan::Gates => t(Dawn, [0.30, 0.22, 0.56], COLD, [0.56, 0.50, 0.76]),
        Plan::Flip => t(Sunset, [0.06, 0.46, 0.42], PALE, [0.20, 0.62, 0.56]),
        Plan::Lifts => t(Overcast, [0.16, 0.28, 0.62], PLAIN, [0.30, 0.44, 0.70]),
        Plan::Barrels => t(Night, [0.56, 0.30, 0.12], WARM, [0.44, 0.26, 0.16]),
        Plan::Gauntlet => t(Night, [0.10, 0.10, 0.12], DARK, [0.40, 0.08, 0.06]),
    }
}
/// What makes a kind of place hard in its own way, beyond what every map of that difficulty has.
fn challenge(p: Plan, t: &mut Tuning) {
    let by = |v: &mut [f64; 2], k: f64| for x in v { *x *= k };
    match p {
        Plan::Coaster => t.width *= 0.64, // a track to race along, not a road
        Plan::Barrels => t.barrel_gap = (t.barrel_gap * 0.74).max(3.1), // rows so close that every turn starts before the last one ends
        Plan::Wind => { by(&mut t.wind, 1.45); by(&mut t.plank, 0.92); t.width *= 0.80 }
        Plan::Cats => by(&mut t.slam, 0.62),
        Plan::Press => by(&mut t.slam, 0.80),
        Plan::Gates => { by(&mut t.gate, 0.64); t.open -= 0.13 }
        Plan::Ferries => { by(&mut t.slide, 0.82); by(&mut t.slide_period, 1.08) }
        Plan::Logs => by(&mut t.period, 1.25),
        Plan::Clock => by(&mut t.spin, 0.74),
        Plan::Lifts => { by(&mut t.gate, 0.94) }
        Plan::Crumble => by(&mut t.hold, 1.12), // the chains are longer instead
        Plan::Gauntlet => { by(&mut t.slam, 0.85); by(&mut t.gate, 0.58); by(&mut t.reload, 0.75); by(&mut t.sweep, 1.15); by(&mut t.hold, 0.92); t.open -= 0.08 }
        _ => {}
    }
    let least = if p == Plan::Cats { 2.3 } else { 2.6 }; for x in &mut t.slam { *x = x.max(least) } // the way below has to be open long enough to roll through
}
/// The story of a kind of place: its own trap by itself, then with a twist, then on other ground, then a finale nothing else has. What lies between changes the rhythm. No two places tell it alike.
fn story(p: Plan) -> Vec<(Section, Lay)> {
    use Section::*; match p {
        // a cheese factory: carried off, between the milk barrels, one belt the wrong way, up the spiral, the goods lift, down the steps, and a belt to take off from
        Plan::Belts => vec![(Belt, PLAIN), (Bend, PLAIN.turn(1.0)), (Slalom, PLAIN.n(3)), (Belt, way(1)), (Climb, PLAIN.rise(1.5).turn(2.4)), (Lifts, PLAIN.n(3)), (Stairs, PLAIN), (Belt, way(2))],
        Plan::Ice => vec![(Ice, PLAIN), (Ramp, PLAIN), (Ice, way(1)), (Stairs, PLAIN), (Ice, way(2)), (Plank, PLAIN), (Ice, way(3))],
        // two pads, a tower, down the outside of it, round a corner in the air, and a leap frog across
        Plan::Bounce => vec![(Bounce, PLAIN), (Hump, PLAIN), (Bounce, way(1)), (Climb, PLAIN.rise(-1.6).turn(2.4)), (Bounce, way(2)), (Zigzag, PLAIN.n(2)), (Bounce, way(3))],
        Plan::Coaster => vec![(Hump, PLAIN), (SBend, PLAIN), (Hump, way(1)), (Climb, PLAIN.rise(1.5).turn(2.7)), (Bend, PLAIN.turn(0.8)), (Hump, way(2)), (Climb, PLAIN.rise(-1.2).turn(1.7)), (Hump, way(3))],
        // stepping stones, two small ferries, a windy pier, a passage to the far side, an old jetty, a ramp, and a barge that sails through gunfire
        Plan::Ferries => vec![(Zigzag, PLAIN.n(2)), (Ferry, PLAIN), (Fan, PLAIN.turn(1.3)), (Ferry, way(1)), (Crumble, way(1)), (Ramp, PLAIN), (Ferry, way(2))],
        Plan::Wind => vec![(Fan, PLAIN), (Hops, PLAIN.n(2)), (Fan, way(1)), (Stairs, PLAIN), (Fan, PLAIN.turn(1.5)), (Plank, PLAIN), (Fan, way(2))],
        Plan::Cats => vec![(Paws, PLAIN.n(3)), (Plank, PLAIN), (Paws, way(1)), (SBend, PLAIN), (Paws, PLAIN.turn(1.5).n(4)), (Hops, PLAIN.n(2)), (Paws, way(2))],
        // weave, hop, weave round a corner, up, and islands with a trap on each
        Plan::Traps => vec![(Traps, PLAIN.n(3)), (Hump, PLAIN), (Traps, way(1).n(3)), (Zigzag, PLAIN.n(2)), (Traps, PLAIN.turn(1.7).n(4)), (Stairs, PLAIN), (Traps, way(2).n(3)), (Climb, PLAIN.rise(-1.2).turn(1.6)), (Traps, way(3))],
        Plan::Clock => vec![(Discs, PLAIN), (Bend, PLAIN.turn(1.2)), (Sweep, PLAIN), (Stairs, PLAIN), (Discs, way(1)), (Climb, PLAIN.rise(-1.2).turn(1.8)), (Sweep, way(1)), (Discs, way(2))],
        Plan::Crumble => vec![(Crumble, PLAIN.n(3)), (Bend, PLAIN.turn(0.9)), (Crumble, way(1)), (Hops, PLAIN.n(2)), (Crumble, PLAIN.turn(1.5).n(4)), (Climb, PLAIN.rise(0.9).turn(2.2)), (Crumble, PLAIN.rise(1.6).n(6))],
        Plan::Logs => vec![(Logs, PLAIN.n(3)), (Stairs, PLAIN), (Logs, PLAIN.turn(1.5).n(3)), (Hops, PLAIN.n(2)), (Logs, PLAIN.rise(-1.1).n(3)), (Bend, PLAIN.turn(1.2)), (Logs, way(1).n(6))],
        Plan::Press => vec![(Press, PLAIN.n(2)), (Plank, PLAIN), (Press, way(1)), (Bend, PLAIN.turn(1.5)), (Stairs, PLAIN), (Press, PLAIN.turn(1.2).n(3)), (Hops, PLAIN.n(2)), (Press, way(2).n(4))],
        Plan::Gates => vec![(Gates, PLAIN.n(2)), (Ramp, PLAIN), (Gates, PLAIN.turn(1.4).n(3)), (Plank, PLAIN), (Stairs, PLAIN), (Gates, PLAIN.rise(-1.4).n(3)), (SBend, PLAIN), (Gates, way(1).n(4))],
        // a leap to begin with, block to block, a snaking bend, a beam to hop, steps, one long block to dash across, a spring pad, and a chequered floor that keeps turning
        Plan::Flip => vec![(Ramp, PLAIN), (Flip, PLAIN), (SBend, PLAIN), (Sweep, PLAIN), (Stairs, PLAIN), (Flip, way(1)), (Bounce, PLAIN), (Flip, way(2))],
        // in through sliding doors, lift to lift, a catwalk, the elevator to the top floor, a bend and the back stairs, and a floor that moves like the sea
        Plan::Lifts => vec![(Gates, PLAIN.n(3)), (Lifts, PLAIN.n(3)), (Plank, PLAIN), (Lifts, way(1)), (Bend, PLAIN.turn(1.4)), (Stairs, PLAIN), (Lifts, way(2))],
        Plan::Barrels => vec![(Slalom, PLAIN.n(3)), (Hops, PLAIN.n(2)), (Slalom, PLAIN.turn(1.3).n(3)), (Stairs, PLAIN), (Slalom, PLAIN.rise(-1.0).n(4)), (Bend, PLAIN.turn(1.5)), (Slalom, way(1))],
        // one of everything, each at its worst
        _ => vec![(Paws, way(2)), (Bend, PLAIN.turn(0.9)), (Cannon, PLAIN), (Hops, PLAIN.n(2)), (Crumble, PLAIN.turn(1.0).n(5)), (Press, way(2).n(3)), (SBend, PLAIN), (Sweep, way(1)), (Stairs, PLAIN), (Gates, PLAIN.rise(-1.2).n(3)), (Bend, PLAIN.turn(1.5)), (Traps, way(1)), (Hops, way(1).n(2)), (Discs, way(2))],
    }
}
/// Official maps tell the story as written. On others the two middle returns of the trap may swap places, and so may what lies between.
fn themed(r: &mut Rng, code: &MapCode, p: Plan) -> Vec<Beat> {
    let mut v = story(p); if crate::stock::theme(code).is_none() && !matches!(p, Plan::Gauntlet | Plan::Clock | Plan::Coaster) { let own = v[v.len() - 1].0; let first = v.iter().position(|b| b.0 == own).unwrap_or(0); for trap in [true, false] { let i: Vec<usize> = (1..v.len() - 1).filter(|&i| i != first && (v[i].0 == own) == trap).collect(); if i.len() > 1 { let (a, b) = (i[pick(r, i.len())], i[pick(r, i.len())]); v.swap(a, b) } } }
    v.into_iter().map(|(s, y)| (s, y, None)).collect()
}
/// The kind of place a code leads to; the same however often the layout has to be retried.
pub fn plan(code: &MapCode) -> Plan { crate::stock::theme(code).unwrap_or_else(|| { let mut r = Rng::new(hash(&format!("{VERSION}/{code}/plan"))); Plan::THEMES.get(pick(&mut r, Plan::THEMES.len() + 3)).copied().unwrap_or_default() }) }
/// The colours of the place; the sky is its own on official maps, and by luck on others.
fn dress(code: &MapCode, plan: Plan, lucky: Look) -> Look { if plan == Plan::Trail { return lucky } let t = theme(plan); Look { mood: if crate::stock::theme(code).is_some() { t.mood } else { lucky.mood }, paint: t.paint, wood: t.wood, floor: t.floor } }
pub fn generate(code: &MapCode) -> Level {
    let plan = plan(code);
    (0..).find_map(|attempt| { let l = match plan { Plan::Climb | Plan::Rush | Plan::Pinball => slopes(code, attempt, plan), _ => lay(code, attempt, plan) }; ((matches!(plan, Plan::Climb | Plan::Rush | Plan::Pinball) || varied(&l)) && clear(&l.route) && (attempt > 40 || crate::legs::dull(&crate::legs::legs(&l)).0.is_empty())).then_some(l) }).expect("some attempt always fits")
}
/// Not one long straight, and about as long as the original course.
fn varied(l: &Level) -> bool {
    let bends = if l.plan != Plan::Trail { 2 } else { l.surfaces.iter().filter(|s| matches!(s.kind, Kind::Arc { .. })).count() };
    bends >= 2 && l.route.last().is_some_and(|s| (105.0..=if l.plan == Plan::Gauntlet { 285.0 } else { 195.0 }).contains(&s.at))
}
fn hash(s: &str) -> u32 { s.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) }

/// Two stretches of the course that are far apart along it must also be apart in space.
fn clear(route: &[Step]) -> bool {
    const APART: f64 = 14.0; const ROOM: f64 = 2.0;
    route.iter().enumerate().all(|(i, a)| route[i..].iter().filter(|b| b.at - a.at > APART).all(|b| (a.x - b.x).hypot(a.z - b.z) > a.half + b.half + ROOM))
}

fn lay(code: &MapCode, attempt: u32, plan: Plan) -> Level {
    use Section::*;
    let mut t = tuning(code.difficulty); challenge(plan, &mut t); let mut r = Rng::new(hash(&format!("{VERSION}/{code}/{attempt}"))); let mut c = Cursor::new(); let lucky = look(&mut r); c.l.look = dress(code, plan, lucky); c.l.plan = plan; c.l.solid_posts = true;
    let order = if plan == Plan::Trail { cast(&mut r, &t) } else { themed(&mut r, code, plan) }; let wide = if plan == Plan::Coaster { t.width } else { t.width.max(0.8) }; let count = order.len();

    c.wood("start", 14.0, 8.0, 0.0); c.rail(Rail::Start); c.go(t.gap[0]);
    let mut top = 0.1; c.wood("deck", 4.5, 6.5 * t.width.min(1.0), top);
    for (n, (section, y, twist)) in order.into_iter().enumerate() {
        let k = n as f64 / (count - 1) as f64; let begin = (c.l.route.len(), c.h, top);
        // mostly set by how far along the course we are, with some luck
        let at = |r: &mut Rng, [a, b]: [f64; 2]| a + (b - a) * (0.7 * k + 0.3 * r.next());
        let mut rest_length = at(&mut r, t.rest); let many = |usual: usize| if y.n > 0 { y.n } else { usual }; let turn = y.turn * coin(&mut r); let rise = if top + y.rise < 0.0 { -y.rise } else { y.rise };
        match section {
            Hops | Zigzag => {
                let side = if section == Zigzag { 0.8 } else { 0.0 }; let mut q = coin(&mut r);
                for _ in 0..many(2 + pick(&mut r, 2)) {
                    c.go(at(&mut r, t.gap)); top = step(&mut r, top);
                    let (len, w) = if side > 0.0 { (3.0 + r.next() * 0.6, 3.4 * t.width) } else { (3.6 + r.next(), (4.2 + r.next() * 1.4) * t.width) };
                    let metal = r.next() < 0.5; c.deck("deck", if metal { Mat::Metal } else { Mat::Wood }, len, w, top, 0.5, q * side); if metal { metal_top(&mut c, &mut r, len, w) }
                    q = -q;
                }
                c.go(at(&mut r, t.gap)); top = step(&mut r, top); if plan == Plan::Bounce { rest_length = 7.5 } // room to straighten up: between pads nobody can steer
            }
            Plank => { let len = 7.0 + r.next() * 3.0; let w = at(&mut r, t.plank); c.deck("plank", Mat::Wood, len, w, top, 0.18, 0.0); c.style(Style::Plank) }
            // the last one is a clock face: one great disc, with both hands going round on it
            Discs if y.way == 2 => {
                c.go(0.8); let radius = 4.0; let q = coin(&mut r); let w = at(&mut r, t.spin) * 0.5 * q; c.drum("disc", Mat::Wood, radius, top, w); let (s, co) = c.h.sin_cos(); let (x, z) = (c.x - s * radius, c.z + co * radius); let fast = at(&mut r, t.sweep) * 0.72;
                for (length, omega) in [(radius * 0.9, fast), (radius * 0.62, fast * 0.6)] { c.l.sweepers.push(Sweeper { x, z, top, length, omega: omega * q, phase: r.next() * 2.0 * PI }) } c.weave_disc(radius, -q * radius * 0.5); c.go(0.8)
            }
            // cogs: side by side in a crooked row, each turning against the one before
            Discs => { let mut w = at(&mut r, t.spin) * coin(&mut r); let n = many(2 + y.way as usize); for i in 0..n {
                c.go(at(&mut r, t.gap).min(1.5)); if y.way == 1 && i > 0 { c.h += if i % 2 == 0 { -0.5 } else { 0.5 } * w.signum() } let radius = if y.way == 1 { 1.95 } else { 2.1 } + r.next() * 0.3;
                c.drum("disc", if r.next() < 0.5 { Mat::Metal } else { Mat::Wood }, radius, top, if y.way == 1 { w * 0.75 } else { w }); if y.way == 1 { w = -w } else { w = at(&mut r, t.spin) * coin(&mut r) } if i + 1 == n { c.go(at(&mut r, t.gap).min(1.5)) }
            } }
            Ramp => { c.ramp("ramp", 4.0, 1.9 * wide, top, top + 0.9); c.go((at(&mut r, t.gap) + 0.6).min(2.5)); top += 0.6; rest_length = 5.4 }
            Logs => {
                let n = many(if k < 0.4 { t.logs - 1 } else { t.logs }); let (one, start) = (at(&mut r, t.period), r.next() * 2.0 * PI); // or all of them as one long wave
                let logs: Vec<_> = (0..n).map(|i| if y.way == 1 { (0.44, one, start - 1.4 * i as f64) } else { (0.40 + 0.06 * r.next(), at(&mut r, t.period), r.next() * 2.0 * PI) }).collect(); c.logs("girder", top, turn, rise, &logs); top += rise
            }
            // way 1: one long passage from side to side, to a landing that lies out of reach; way 2: a barge that sails straight on between guns, with everyone aboard dodging
            Ferry if y.way > 0 => {
                let period = at(&mut r, t.slide_period); let w = 4.1 * wide.max(0.85); let phase = r.next() * 2.0 * PI; let sails = y.way == 2; let (len, far, side) = if sails { (5.4, 5.0, 0.0) } else { (5.0, 2.4, coin(&mut r)) }; let first = c.l.route.len(); let (x0, z0) = (c.x, c.z); let (s, co) = c.h.sin_cos();
                c.go(0.45); let ahead = if sails { far } else { 0.0 }; c.shift(ahead, side * far); c.slider(Mat::Wood, len, w, top, sails, far, period * if sails { 2.6 } else { 1.9 }, phase); c.shift(ahead, side * far); c.go(0.45); // near enough to roll aboard
                if sails { for p in &mut c.l.route[first..] { p.half = p.half.max(6.0) } let (speed, reload, start, back) = (at(&mut r, t.shot), at(&mut r, t.reload), r.next(), 4.6); let mut q = coin(&mut r); for i in 0..3 { let d = 5.2 + 3.0 * i as f64; c.l.cannons.push(crate::level::Cannon { x: x0 + s * d - co * q * back, z: z0 - co * d - s * q * back, top, heading: c.h + q * PI / 2.0, reach: back + w * 0.32, speed, period: reload, phase: reload * (start + 0.4 * i as f64) }); q = -q } }
            }
            Ferry => { for _ in 0..many(2) {
                c.go(at(&mut r, t.gap).min(1.5)); let (amp, period, phase) = (at(&mut r, t.slide), at(&mut r, t.slide_period), r.next() * 2.0 * PI); let w = 3.4 * wide.max(0.85); let mat = if r.next() < 0.5 { Mat::Metal } else { Mat::Wood }; c.slider(mat, 3.4, w, top, false, amp, period, phase); if mat == Mat::Metal { metal_top(&mut c, &mut r, 3.4, w) } } c.go(at(&mut r, t.gap).min(1.5)) }
            // an old rope bridge: long narrow boards that hold for longer
            Crumble if y.way == 1 => { for i in 0..3 { c.go(if i == 0 { at(&mut r, t.gap) * 0.7 } else { 0.55 }); let hold = at(&mut r, t.hold) * 1.35; c.deck("cracked", Mat::Wood, 5.0, 1.35 * t.width.max(0.8), top, 0.2, 0.0); c.style(Style::Cracked); c.motion(Motion::Crumble { hold }) } c.go(at(&mut r, t.gap) * 0.7) }
            Crumble => {
                let n = many(3 + pick(&mut r, 2)); for i in 0..n { c.go(at(&mut r, t.gap) * 0.75); if i > 0 { c.h += turn / (n - 1) as f64 } top += rise / n as f64; let hold = at(&mut r, t.hold); c.deck("cracked", Mat::Wood, 2.5, 2.5 * t.width, top, 0.2, 0.0); c.style(Style::Cracked); c.motion(Motion::Crumble { hold }) }
                c.go(at(&mut r, t.gap) * 0.75)
            }
            // two beams from opposite sides, one after the other
            Sweep => for i in 0..1 + y.way as usize {
                // the beam stays over its own deck, clear of anyone waiting next to it
                let w = 4.0 * wide.min(1.05) * if y.way == 1 { 0.8 } else { 1.0 }; let reach = w + 0.2; let len = 2.0 * reach + 1.2; let metal = r.next() < 0.6; c.deck("sweep", if metal { Mat::Metal } else { Mat::Wood }, len, w, top, 0.5, 0.0); if metal { metal_top(&mut c, &mut r, len, w) }
                let q = if i == 1 { -c.l.sweepers.last().expect("the first beam").omega.signum() } else { coin(&mut r) }; let d = len / 2.0; let (s, co) = c.h.sin_cos(); let (back, side) = (len - d, q * (w / 2.0 + 0.2)); let omega = at(&mut r, t.sweep) * if y.way == 1 { q } else { coin(&mut r) }; c.l.sweepers.push(Sweeper { x: c.x - s * back + co * side, z: c.z + co * back + s * side, top, length: reach, omega, phase: r.next() * 2.0 * PI })
            },
            // from pad to pad: the landing has to be aimed while still in the air. Way 1 climbs a tower, way 2 turns on a landing in between, way 3 leaps from side to side
            Bounce if plan == Plan::Bounce => { let n = [2, 3, 2, 4][y.way as usize % 4]; let q = coin(&mut r); for i in 0..n { if i > 0 { c.go(at(&mut r, t.bounce_gap) * [0.92, 0.72, 0.84, 0.80][y.way as usize % 4]); top += [0.2, 0.75, 0.3, 0.1][y.way as usize % 4]; if y.way == 2 { c.h += 0.35 * q; c.arc("bend", Mat::Wood, 4.6, 1.1 * q, 3.0 * wide, top) } }
                let side = if y.way == 3 { q * if i % 2 == 0 { 0.3 } else { -0.3 } } else { 0.0 }; c.deck("pad", Mat::Metal, PAD, 2.7 * wide, top, 0.5, side); c.style(Style::Pad); c.motion(Motion::Bounce { up: BOUNCE }) } c.go(at(&mut r, t.bounce_gap)); top = (top + if y.way == 3 { -0.5 } else { 0.3 }).max(0.0); rest_length = 5.0 }
            Bounce => { c.deck("pad", Mat::Metal, PAD, 2.6, top, 0.5, 0.0); c.style(Style::Pad); c.motion(Motion::Bounce { up: BOUNCE }); c.go(at(&mut r, t.bounce_gap)); top += 0.5 + r.next() * 0.3; rest_length = 5.8 }
            Belt if plan == Plan::Belts => {
                let v = (at(&mut r, t.belt) * 1.4).min(2.4); /* a belt that runs backwards has to leave enough speed for the jump after it */
                let belt = |c: &mut Cursor, len: f64, w: f64, top: f64, speed: f64| { c.deck("belt", Mat::Metal, len, w * wide, top, 0.4, 0.0); c.style(Style::Belt); c.motion(Motion::Belt { speed }) };
                match y.way {
                    0 => { belt(&mut c, 8.0, 2.6, top, v * 0.8); c.go(1.4) } // carried along, and off the end
                    1 => { belt(&mut c, 7.0, 2.4, top, -v * 0.8); c.go(0.9) } // the only one that runs the wrong way: arrive with speed and keep pushing
                    _ => { belt(&mut c, 8.5, 2.2, top, v); c.go(3.3); top = (top - 0.6).max(0.0); rest_length = 7.5 } // a run-up: the last leap is too far for a wheel that brakes
                }
            }
            // a belt alone hardly bothers anyone; this one runs through two gates, or away from them
            Belt => {
                let v = at(&mut r, t.belt) * if r.next() < 0.55 { 0.8 } else { -0.8 }; let w = 4.0 * wide; c.deck("belt", Mat::Metal, 9.6, w, top, 0.4, 0.0); c.style(Style::Belt); c.motion(Motion::Belt { speed: v });
                let (period, start) = (at(&mut r, t.gate), r.next()); for i in 0..2 { let p = c.on(3.0 + 4.4 * i as f64, 0.0); c.l.gates.push(Gate { x: p.x, z: p.z, top, heading: p.heading, wide: w / 2.0, open: t.open + 0.08, amp: (w / 2.0 - t.open - 0.28).min(0.85), period, phase: 2.0 * PI * (start + 0.3 * i as f64) }) }
            }
            // way 1 is the far end of the cellar: narrower, with more rows and every one closer to the next
            Slalom => {
                let last = y.way == 1; let (more, room) = if last { (3, 4.4) } else if plan == Plan::Barrels { (1, 5.8) } else { (0, 4.6) }; let n = many(3 + more + (k > 0.6 && !last) as usize); let each = t.barrel_gap * if last { 0.94 } else { 1.0 }; let len = each * (n + 1) as f64; let w = room * wide.max(0.9); c.bed("yard", Mat::Wood, len, w, top, turn, rise); top += rise;
                let rows: Vec<_> = (0..n).map(|i| (each * (i + 1) as f64, if last { (i % 2) as f64 * 0.99 } else { r.next() })).collect(); c.barrels(len, w, &rows)
            }
            Fan => {
                // way 1 has a hop in the middle of the gust; way 2 is a string of small decks with a fan on either side
                let (parts, gap, len) = match y.way { 1 => (2, 1.1, 9.0), 2 => (4, 1.1, 14.5), _ => (1, 0.0, 9.0) }; let w = if twist == Some(Twist::Barrels) { 3.5 } else if y.way == 2 { 2.7 * t.width } else { 2.8 * t.width }; let metal = r.next() < 0.5; let each = (len - gap * (parts - 1) as f64) / parts as f64; let (h, x0, z0) = (c.h, c.x, c.z);
                for i in 0..parts { if i > 0 { c.go(gap) } c.bed("windy", if metal { Mat::Metal } else { Mat::Wood }, each, w, top, turn, 0.0); if metal && turn == 0.0 { metal_top(&mut c, &mut r, each, w) } }
                let mut q = if turn == 0.0 { coin(&mut r) } else { -turn.signum() }; let fans = if y.way == 2 { 2 } else { 1 }; let (period, start) = (3.6 + r.next() * 1.4, r.next()); // round a corner it blows outwards
                for i in 0..fans { let p = if turn != 0.0 { c.on(each / 2.0, 0.0) } else { let d = len * (i as f64 + 0.5) / fans as f64; let (s, co) = h.sin_cos(); Spot { x: x0 + s * d, y: top, z: z0 - co * d, heading: h } }; c.l.fans.push(crate::level::Fan { x: p.x, z: p.z, top, heading: p.heading + q * PI / 2.0, half: 3.0, back: w / 2.0 + 1.5, force: at(&mut r, t.wind), period, phase: 2.0 * PI * (start + 0.5 * i as f64) }); q = -q }
                if twist == Some(Twist::Barrels) { let rows = [(2.6, r.next()), (6.2, r.next())]; c.barrels(len, w, &rows) }
            }
            Cannon => {
                let w = 4.0 * wide.min(1.05); let len = 5.5 + 4.0 * (t.cannons - 1) as f64; let first = c.l.route.len(); c.wood("range", len, w, top); for s in &mut c.l.route[first..] { s.half = 6.0 }
                let mut q = coin(&mut r); let (s, co) = c.h.sin_cos(); let (speed, period, start) = (at(&mut r, t.shot), at(&mut r, t.reload), r.next()); let back = 4.6; let reach = back + w * 0.32;
                for i in 0..t.cannons { let left = len - 2.75 - 4.0 * i as f64; let (cx, cz) = (c.x - s * left, c.z + co * left); // middle of the line of fire
                    c.l.cannons.push(crate::level::Cannon { x: cx - co * q * back, z: cz - s * q * back, top, heading: c.h + q * PI / 2.0, reach, speed, period, phase: period * (start + 0.5 * i as f64) });
                    let land = reach - back; c.l.puddles.push(Puddle { x: cx + co * q * land, z: cz + s * q * land, top, r: 0.75 }); q = -q }
            }
            // slabs that do not line up, then a rink with curling stones, a double bend to drift through, and at last a bend with stones on it
            Ice if plan == Plan::Ice => { let g = at(&mut r, t.grip); let ice = |c: &mut Cursor| { c.style(Style::Slick); c.motion(Motion::Slip { grip: g, cheese: false }) }; let w = 3.6 * t.width.max(0.85);
                match y.way {
                    0 => { let mut q = coin(&mut r); for i in 0..3 { if i > 0 { c.go(at(&mut r, t.gap) * 0.65) } c.deck("slick", Mat::Metal, 4.6, w * 0.86, top, 0.5, if i > 0 { 0.55 * q } else { 0.0 }); ice(&mut c); q = -q } }
                    1 => { c.deck("slick", Mat::Metal, 15.6, w, top, 0.5, 0.0); ice(&mut c); stones_on(&mut c, &mut r, &t, k, 3, 4.2, w) }
                    2 => { let (q, radius) = (coin(&mut r), 6.6 + r.next()); for q in [q, -q] { c.arc("slick", Mat::Metal, radius, q * (0.85 + r.next() * 0.2), w * 0.92, top); ice(&mut c) } }
                    _ => { let radius = 8.5; c.arc("slick", Mat::Metal, radius, 1.9 * coin(&mut r), w, top); ice(&mut c); stones_on(&mut c, &mut r, &t, k, 3, 4.6, w) }
                } }
            Ice => {
                let cheese = r.next() < 0.5 && twist.is_some(); let stones = if twist.is_none() { 2 } else { 0 }; let len = if stones > 0 { 11.4 } else { 9.0 }; let w = 3.9 * t.width.max(0.85); let g = at(&mut r, t.grip); c.deck("slick", Mat::Metal, len, w, top, 0.5, 0.0); c.style(Style::Slick); c.motion(Motion::Slip { grip: g, cheese });
                if twist == Some(Twist::Barrels) { let rows = [(5.0, r.next())]; /* one row: there is no turning quickly on ice */ c.barrels(len, w, &rows) } else { stones_on(&mut c, &mut r, &t, k, stones, 4.2, w) }
            }
            // one long block, to be crossed in a single dash between two turns
            Flip if y.way == 1 => { let period = at(&mut r, t.flip) * 1.2; c.go(0.9); c.deck("flip", Mat::Metal, 9.0, 2.5 * t.width.max(0.8), top, 0.3, 0.0); c.style(Style::Block); c.motion(Motion::Flip { period, phase: period * r.next() }); c.go(0.9) }
            // a chequered floor: two rows of tiles side by side, never both turning, and always a safe one to steer to
            Flip if y.way == 2 => { let (period, start, w, q) = (at(&mut r, t.flip) * 0.75, r.next(), 1.95, coin(&mut r)); c.go(0.9); for i in 0..6 { if i > 0 { c.go(0.06) } let phase = start - 0.27 * i as f64; c.deck("flip", Mat::Metal, 2.34, w, top, 0.3, q * (w / 2.0 + 0.03)); c.style(Style::Block); c.motion(Motion::Flip { period, phase: period * phase });
                let mut other = *c.l.surfaces.last().expect("the tile"); let (s, co) = c.h.sin_cos(); other.x -= co * q * (w + 0.06); other.z -= s * q * (w + 0.06); other.motion = Motion::Flip { period, phase: period * (phase + 0.5) }; c.l.surfaces.push(other) } c.go(0.9) }
            Flip => {
                let period = at(&mut r, t.flip); let start = r.next(); let n = many(3);
                for i in 0..n { c.go(at(&mut r, t.gap) * 0.7); c.deck("flip", Mat::Metal, 2.7, 2.7 * t.width.max(0.8), top, 0.3, 0.0); c.style(Style::Block); c.motion(Motion::Flip { period, phase: period * (start - 0.22 * i as f64) }) }
                c.go(at(&mut r, t.gap) * 0.7)
            }
            // islands: a hop from one to the next, and a trap on this side or that
            Traps if y.way == 3 => { let mut q = coin(&mut r); for i in 0..4 { if i > 0 { c.go(at(&mut r, t.gap).min(1.3)) } let (len, w) = (4.4, 3.3 * wide.max(0.88)); c.wood("traps", len, w, top); let turned = (r.next() - 0.5) * 0.24; let p = c.on(2.6, q * (w / 2.0 - TRAP_ACROSS - 0.15)); c.l.traps.push(Trap { x: p.x, z: p.z, top, heading: p.heading + turned }); c.weave(len, &[(0.0, -q * 0.25), (1.6, -q * 0.62), (3.5, -q * 0.62), (len, 0.0)]); q = -q } }
            Traps => {
                // way 1 shuts the whole width, to be hopped; way 2 takes turns: weave, hop, weave, hop
                let n = many(3 + (k > 0.5) as usize); let w = 4.5 * wide.max(0.88) * if y.way == 1 { 0.62 } else { 1.0 }; let row = [3.3, 4.6, 5.4][y.way as usize]; let len = row * (n + 1) as f64 - if y.way == 0 { 0.0 } else { 1.0 }; c.bed("traps", Mat::Wood, len, w, top, turn, 0.0); let cols = (w / 1.2).floor() as usize; let each = w / cols as f64;
                let mut knots = vec![(0.0, 0.0)]; let mut last = cols / 2; for i in 1..=n { let shut = y.way == 1 || y.way == 2 && i % 2 == 0; let free: Vec<usize> = (0..cols).filter(|c| c.abs_diff(last) == 1).collect(); if !shut { last = free[pick(&mut r, free.len())] } let d = row * i as f64; // a lane next to the last one, near enough to get there
                    if shut { let row = ((w - 0.1) / 1.02) as usize; for col in 0..row { let p = c.on(d, 1.02 * (col as f64 - (row - 1) as f64 / 2.0)); c.l.traps.push(Trap { x: p.x, z: p.z, top, heading: p.heading }) } continue } // side by side: nothing gets through between them
                    for col in 0..cols { let q = (col as f64 + 0.5) * each - w / 2.0; let turned = (r.next() - 0.5) * 0.24; if col == last { for e in [-0.7, 0.7] { knots.push((d + e, q)) } } else { let p = c.on(d, q); c.l.traps.push(Trap { x: p.x, z: p.z, top, heading: p.heading + turned }) } } }
                knots.push((len, 0.0)); c.weave(len, &knots)
            }
            Paws => {
                // way 1: all from one side, in quick file along it; way 2: both sides clap at once, up a slope
                let n = many(3 + (plan == Plan::Cats) as usize); let w = 3.7 * wide; let each = if y.way == 1 { 2.6 } else { 3.6 }; let n = if y.way == 1 { n + 1 } else { n }; let len = each * n as f64 + 0.9; let rise = if y.way == 2 { 0.9 } else { 0.0 }; let first = c.l.route.len(); c.bed("paws", Mat::Wood, len, w, top, turn, rise); for s in &mut c.l.route[first..] { s.half = 5.0 }
                let mut q = coin(&mut r); let (period, start) = (at(&mut r, t.slam), r.next()); let (across, wave) = match (plan, y.way) { (_, 1) => (w * 0.38, -0.21), (_, 2) => (w * 0.26, -0.35), (Plan::Cats, _) => (w * 0.39, -0.33), _ => (w * 0.32, -0.37) }; // cats strike a little faster than a wheel rolls
                for i in 0..n { let d = each * (i as f64 + 0.4) + 0.6; for side in if y.way == 2 { vec![q, -q] } else { vec![q] } { let p = c.on(d, side * (w / 2.0 - across)); c.l.presses.push(crate::level::Press { x: p.x, z: p.z, top: p.y, heading: p.heading, along: 0.62, across, period, phase: period * (start + wave * i as f64), side }) } if y.way != 1 { q = -q } }
                top += rise
            }
            // the last ones stand on steps of their own, with a hop from one to the next
            Press if y.way == 2 => { let n = many(3); let (period, start) = (at(&mut r, t.slam), r.next()); for i in 0..n { if i > 0 { c.go(at(&mut r, t.gap).min(1.3)); top += 0.25 } let w = 2.6 * wide; c.deck("press", Mat::Metal, 3.8, w, top, 0.5, 0.0); metal_top(&mut c, &mut r, 3.8, w); let p = c.on(2.2, 0.0); c.l.presses.push(crate::level::Press { x: p.x, z: p.z, top, heading: p.heading, along: 0.80, across: w / 2.0 + 0.05, period, phase: period * (start - 0.36 * i as f64), side: 0.0 }) } }
            Press => {
                let belt = y.way == 1; let n = many(2 + belt as usize + (k > 0.4) as usize); let w = 3.0 * wide * if belt { 0.6 } else { 1.0 }; let each = 4.0; let len = each * n as f64 + 0.4; c.bed("press", Mat::Metal, len, w, top, turn, 0.0);
                if belt { c.style(Style::Belt); c.motion(Motion::Belt { speed: -(0.5 * at(&mut r, t.belt)).min(1.0) }) } else if turn == 0.0 { metal_top(&mut c, &mut r, len, w) } // a belt that drags the wheel back under the weights
                let (period, start) = (at(&mut r, t.slam), r.next()); for i in 0..n { let p = c.on(each * (i as f64 + 0.55), 0.0); c.l.presses.push(crate::level::Press { x: p.x, z: p.z, top, heading: p.heading, along: 0.80, across: w / 2.0 + 0.05, period, phase: period * (start - if belt { 0.36 } else { 0.40 } * i as f64), side: 0.0 }) }
            }
            Gates => {
                // way 1: openings that all swing together, one behind the other, close enough to be taken in one curve
                let n = many(2 + (k > 0.4) as usize); let w = 4.3 * wide; let each = if y.way == 1 { 2.9 } else { 4.2 }; let len = each * n as f64 + 0.6; c.bed("gates", Mat::Metal, len, w, top, turn, rise); if turn == 0.0 && rise == 0.0 { metal_top(&mut c, &mut r, len, w) } let amp = (w / 2.0 - t.open - 0.2).min(0.95);
                let (period, start) = (at(&mut r, t.gate) * if y.way == 1 { 1.25 } else { 1.0 }, r.next()); for i in 0..n { let p = c.on(each * (i as f64 + 0.6), 0.0); c.l.gates.push(Gate { x: p.x, z: p.z, top: p.y, heading: p.heading, wide: w / 2.0, open: t.open, amp, period, phase: 2.0 * PI * (start + if y.way == 1 { -0.11 } else { 0.3 } * i as f64) }) }
                top += rise
            }
            Lifts => {
                let (period, start) = (at(&mut r, t.gate), r.next()); let (n, w) = if plan == Plan::Lifts { (many(4), 2.4 * wide) } else { (many(3), 3.3 * wide.max(0.85)) };
                // way 1: the elevator, one great platform up to the next floor; way 2: a row of narrow ones that rise and sink as one long wave, to be ridden like the sea
                if y.way == 1 { c.go(0.3); c.deck("lift", Mat::Metal, 5.6, w * 1.1, top + 0.8, 0.4, 0.0); metal_top(&mut c, &mut r, 5.6, w * 1.1); c.motion(Motion::Lift { amp: 0.9, period: period * 1.7, phase: 2.0 * PI * start }); c.go(0.3); top += 1.6 }
                else if y.way == 2 { c.go(0.8); for i in 0..10 { if i > 0 { c.go(0.05) } c.deck("lift", if i % 2 == 0 { Mat::Metal } else { Mat::Wood }, 1.6, 2.1 * wide, top, 0.4, 0.0); c.motion(Motion::Lift { amp: 0.5, period, phase: 2.0 * PI * (start - 0.1 * i as f64) }) } c.go(0.8) }
                else { let far = if plan == Plan::Lifts { 1.75 } else { 1.4 }; for i in 0..n { c.go(at(&mut r, t.gap).min(far)); if i > 0 { c.h += turn / (n - 1) as f64 } top += rise / n as f64; let amp = at(&mut r, t.lift); c.deck("lift", if i % 2 == 0 { Mat::Metal } else { Mat::Wood }, 3.2, w, top, 0.4, 0.0); if i % 2 == 0 { metal_top(&mut c, &mut r, 3.2, w) } c.motion(Motion::Lift { amp, period, phase: 2.0 * PI * (start + if rise != 0.0 { 0.13 } else { 0.25 } * i as f64) }) }
                    c.go(at(&mut r, t.gap).min(far)) }
            }
            Bend => bend(&mut c, &mut r, &t, top, turn),
            SBend => { let (turn, radius) = ((1.0 + r.next() * 0.35) * coin(&mut r), 4.6 + r.next()); let metal = r.next() < 0.5; for q in [1.0, -1.0] { c.arc("bend", if metal { Mat::Metal } else { Mat::Wood }, radius, turn * q, 2.25 * t.width, top); if metal { c.style(Style::Grate) } } }
            Climb => { let rise = if rise != 0.0 { rise } else if top < 1.4 { 1.2 } else { -1.2 }; let turn = if turn != 0.0 { turn } else { (2.2 + r.next() * 0.75) * coin(&mut r) }; /* below half a circle, which is as far as ground_at can tell */ c.climb("spiral", Mat::Wood, 5.2 + r.next(), turn, 2.3 * t.width, top, rise); top += rise }
            Stairs => { let up = if top < 1.3 { 0.14 } else { -0.14 }; for _ in 0..7 { top += up; c.wood("step", 0.95, 2.6 * wide, top); } }
            // the crest is missing: over the top at full speed, and down on the far slope. Way 1: a row of little bumps; way 2: a long climb and the big drop; way 3: three leaps, each lower and further than the last
            Hump if plan == Plan::Coaster => { let w = 2.1 * wide; match y.way {
                1 => for i in 0..4 { let h = if i % 2 == 0 { 0.45 } else { 0.6 }; c.ramp("ramp", 2.6, w, top, top + h); c.ramp("crest", 2.6, w, top + h, top) },
                2 => { c.ramp("ramp", 6.5, w, top, top + 1.7); c.metal("crest", 1.8, w, top + 1.7); c.go(1.2); let down = (top + 1.5).min(2.6); c.ramp("ramp", 8.0, w * 0.9, top + 1.5, top + 1.5 - down); top += 1.5 - down }
                3 => for i in 0..3 { let low = (top - 0.45).max(0.0); c.ramp("ramp", 3.0, w, top, top + 0.75); c.go((at(&mut r, t.gap) + 0.5 + 0.2 * i as f64).min(2.6)); c.ramp("crest", 3.8, w, top + 0.4, low); top = low },
                _ => { c.ramp("ramp", 3.2, w, top, top + 0.8); c.go(at(&mut r, t.gap) + 0.8); c.ramp("crest", 3.4, w, top + 0.5, top) }
            } }
            Hump => { let w = 2.1 * wide; c.ramp("ramp", 3.0, w, top, top + 0.8); c.metal("crest", 1.6, w, top + 0.8); c.style(Style::Plates { across: 1, along: 1, chequered: true }); c.ramp("ramp", 3.0, w, top + 0.8, top) }
        }
        // the twist: wind or gunfire across the middle of what was just laid
        if let Some(q) = twist && q != Twist::Barrels && begin.1 == c.h && let Some(&mid) = c.l.route.get((begin.0 + c.l.route.len()) / 2) {
            let last = c.l.route[c.l.route.len() - 1].at; let half = ((last - c.l.route[begin.0].at) / 2.0).clamp(2.0, 3.6); let wide = c.l.route[begin.0..].iter().map(|s| s.half).fold(0.0, f64::max).min(4.0); let side = coin(&mut r); let heading = c.h + side * PI / 2.0; let phase = r.next();
            if q == Twist::Wind { c.l.fans.push(crate::level::Fan { x: mid.x, z: mid.z, top: begin.2, heading, half, back: wide + 1.5, force: at(&mut r, t.wind) * 0.8, period: 3.4 + r.next(), phase: phase * 2.0 * PI }) }
            else { let (s, co) = heading.sin_cos(); let back = 4.6;
                let (f, g) = c.h.sin_cos(); let shut = |d: f64| c.l.posts.iter().any(|p| p.barrel && (p.pos[0] - mid.x).hypot(p.pos[2] - mid.z) < 8.0 && ((p.pos[0] - mid.x) * f - (p.pos[2] - mid.z) * g - d).abs() < 0.9); let d = [0.0, 1.0, -1.0, 1.5, -1.5, 2.0, -2.0].into_iter().find(|d| !shut(*d)).unwrap_or(0.0); let mid = Step { x: mid.x + f * d, z: mid.z - g * d, ..mid }; // between two rows of barrels
                let period = at(&mut r, t.reload); c.l.cannons.push(crate::level::Cannon { x: mid.x - s * back, z: mid.z + co * back, top: begin.2, heading, reach: back + wide * 0.6, speed: at(&mut r, t.shot), period, phase: period * phase }) }
            for s in &mut c.l.route[begin.0..] { s.half = s.half.max(wide + 2.5) }
        }
        // a place to catch your breath, and to start again from
        let width = (4.2 + r.next() * 1.2) * t.width.max(0.75);
        c.checkpoint("deck", rest_length, width, top); if rest_length > 4.8 && width > 4.0 { c.rail(Rail::Sides) }
        // turn a corner now and then, so courses do not run in a straight line
        if plan == Plan::Trail && !matches!(section, Bend | SBend | Climb) && r.next() < 0.45 && n + 1 < count { bend(&mut c, &mut r, &t, top, 0.0); c.wood("deck", 2.8, 4.0 * t.width, top); }
        if top > 2.6 { c.go(1.1); top -= 1.0; c.wood("deck", 5.0, 5.0 * wide, top); }
    }
    c.go(t.gap[1]); c.l.finish = c.wood("finish", 9.0, 7.0, top); c.rail(Rail::Finish);
    // balloons drifting beside the course, never over it
    for _ in 0..24 {
        if c.l.balloons.len() >= 5 { break } let s = c.l.route[pick(&mut r, c.l.route.len())]; let (a, d) = (r.next() * 2.0 * PI, 13.0 + r.next() * 16.0); let p = [s.x + a.cos() * d, r.next() * 9.0 - 2.5, s.z + a.sin() * d]; let silk = pick(&mut r, crate::gadgets::SILK_COUNT); let turn = r.next() * 2.0 * PI;
        if c.l.route.iter().all(|q| (q.x - p[0]).hypot(q.z - p[2]) > 10.0) && c.l.balloons.iter().all(|b| (b.at[0] - p[0]).hypot(b.at[2] - p[2]) > 9.0) { c.l.balloons.push(Balloon { at: p, silk, turn }) }
    }
    c.done()
}
/// One slope: how wide and steep it is, what stands in its rows (b: a bumper on either side of the middle, t: three bumpers, c: a crate in the middle, e: crates at the edges, w: a wall of crates over one half, now this and now that, k: crates between the lanes, s: split in two all the way down, dot: nothing), and what comes after its landing.
struct Tier { wide: f64, steep: f64, rows: &'static str, then: After }
#[derive(Clone, Copy, PartialEq)] enum After { Paddles, Stairs, Curve, Snake, Nothing }
/// Every slope of a map is another game: open, tight, a zigzag, a crowd.
fn tiers(p: Plan) -> Vec<Tier> {
    use After::*; let t = |wide, steep, rows, then| Tier { wide, steep, rows, then };
    match p {
        Plan::Climb => vec![t(1.0, 0.8, "bcb.b", Paddles), t(0.86, 1.0, "w.wk.", Snake), t(1.1, 1.15, "ebckb", Nothing)],
        Plan::Rush => vec![t(1.0, 0.9, "bcbe", Curve), t(0.62, 1.35, "c.e.", Stairs), t(1.0, 0.8, "bw.w", Paddles), t(1.15, 1.2, "sssss", Nothing)],
        _ => vec![t(1.0, 0.9, "btbtb", Paddles), t(0.7, 1.2, "b.t.b", Curve), t(1.1, 0.85, "cw.wt", Snake), t(1.2, 1.1, "tbtbtb", Nothing)],
    }
}
/// Wide slopes between flat landings. Balls keep to three lanes; bumpers stand between the lanes and blocks stop a lane.
fn slopes(code: &MapCode, attempt: u32, plan: Plan) -> Level {
    let mut r = Rng::new(hash(&format!("{VERSION}/{code}/{attempt}"))); let mut c = Cursor::new(); let lucky = look(&mut r); c.l.look = dress(code, plan, lucky); c.l.solid_posts = true; c.l.plan = plan; let d = code.difficulty as usize; let up = plan == Plan::Climb;
    let full = [8.0, if up { 7.2 } else { 6.6 }, 6.4][d]; let tiers = tiers(plan); let pinball = plan == Plan::Pinball; let step = if up || pinball { 3.1 } else { 3.6 }; let fall = if up { [2.0, 2.5, 2.9][d] } else { -[1.7, 1.9, 2.1][d] * if pinball { 1.45 } else { 1.0 } };
    let mut top = if up { 0.0 } else { -fall * tiers.iter().map(|t| t.steep).sum::<f64>() + 0.4 + 0.5 * tiers.len() as f64 }; c.l.checkpoints[0].y = top;
    c.wood("start", 14.0, 8.0, top); c.rail(Rail::Start);
    let mut open = coin(&mut r); let count = tiers.len(); for (n, tier) in tiers.into_iter().enumerate() {
        let (wide, rise) = (full * tier.wide, fall * tier.steep); let marks: Vec<char> = tier.rows.chars().take(tier.rows.len() - (d == 0) as usize).collect(); let rows = marks.len(); let guns = if pinball { 0 } else if up { n + 1 } else { 1 + (n > 1) as usize };
        let length = step * rows as f64 + 2.6; let (x0, z0, h) = (c.x, c.z, c.h); let slope = rise / length; c.ramp("slope", length, wide, top, top + rise); c.style(Style::Painted);
        let (s, co) = h.sin_cos(); let put = |d: f64, q: f64| (x0 + s * d + co * q, z0 - co * d + s * q); let col = |i: i32| i as f64 * wide * 0.18; // five columns, -2 to 2; balls use the even ones
        for q in [-1.0, 1.0] { let (x, z) = put(length / 2.0, q * (wide / 2.0 + 0.10)); c.l.blocks.push(Block { x, z, heading: h, along: length / 2.0, across: 0.16, base: top + rise / 2.0, rise: slope, h: 0.62, wall: -q }) }
        let mut knots = vec![(0.0, 0.0)]; let mut line = 0i32; let mut stops: Vec<(i32, f64)> = vec![];
        for k in 0..rows {
            let d = step * (k as f64 + 0.75) + 0.4; let ground = top + slope * d; let bumper = |c: &mut Cursor, i: i32| { let (x, z) = put(d, col(i)); c.l.bumpers.push(Bumper { x, z, top: ground }) }; let crate_ = |c: &mut Cursor, i: i32| { let (x, z) = put(d, col(i)); c.l.blocks.push(Block { x, z, heading: h, along: 0.5, across: wide * 0.10, base: ground, rise: slope, h: 0.95, wall: 0.0 }) };
            let odd = line % 2 != 0; let next: Vec<i32> = match marks[k] {
                't' => { for i in [-2, 0, 2] { bumper(&mut c, i) } vec![-1, 1] }
                'b' => { bumper(&mut c, -1); bumper(&mut c, 1); if odd { vec![line - 1, line + 1] } else { vec![line] } }
                'k' => { crate_(&mut c, -1); crate_(&mut c, 1); if odd { vec![line - 1, line + 1] } else { vec![line] } } // close to the guns, so that no lane is safe
                'c' => { crate_(&mut c, 0); stops.push((0, d)); vec![-1, 1] }
                'e' => { crate_(&mut c, -2); crate_(&mut c, 2); stops.push((-2, d)); stops.push((2, d)); vec![-1, 0, 1] }
                'w' => { open = -open; let q = open as i32; for i in [-2, -1] { crate_(&mut c, i * q) } stops.push((-2 * q, d)); vec![0, q] }
                's' => { let i = [-1, 0, -1, -2][k % 4]; for b in if k % 2 == 0 { vec![-2, 0] } else { vec![-1] } { bumper(&mut c, b) } vec![i] } // the wide side winds gently between bumpers
                _ => vec![line],
            };
            let near = next.iter().map(|i| (i - line).abs()).min().unwrap_or(0); let next: Vec<i32> = next.into_iter().filter(|i| (i - line).abs() == near).collect(); line = next[pick(&mut r, next.len())]; knots.push((d, col(line)));
        }
        knots.push((length, 0.0)); c.weave(length, &knots);
        // the guns: one, then two, then three, at the top of the slope and firing down it
        let speed = [4.6, 5.6, 6.6][d] + if up { 0.0 } else { 2.4 }; let period = [3.4, 2.4, 2.2][d] * (0.75 + 0.25 * guns as f64); let start = r.next(); 
        let (gx, gz, gh, gtop) = if up { (c.x, c.z, h + PI, top + rise) } else { (x0, z0, h, top) };
        let lanes: Vec<[f64; 2]> = [-2, 0, 2].map(|i| { let blocked = stops.iter().filter(|s| s.0 == i).map(|s| if up { length - s.1 } else { s.1 }).fold(length + 0.5, f64::min); [col(i) * if up { -1.0 } else { 1.0 }, blocked - 0.6] }).to_vec();
        let mut lanes = lanes; lanes.retain(|l| l[1] > length * 0.45); lanes.sort_by(|a, b| a[0].total_cmp(&b[0])); // no shots that burst right in front of the gun
        // a rail parts the last slope: bumpers on the wide side, and on the right a narrow straight way with every ball rolling past right behind the rail
        let split = tier.rows.starts_with('s'); if split { let rail = wide / 2.0 - 1.29; let (from, to) = (4.5, length - 1.0); let d = (from + to) / 2.0; let (x, z) = put(d, rail); c.l.blocks.push(Block { x, z, heading: h, along: (to - from) / 2.0, across: 0.08, base: top + slope * d, rise: slope, h: 0.95, wall: 0.0 }); lanes = vec![[rail - 0.56, length - 0.1]] }
        let period = period.max(if up { [8.0, 6.5, 5.0] } else { [3.4, 2.7, 2.2] }[d] * guns as f64 / lanes.len() as f64) * if split { 0.5 } else { 1.0 }; // always time to slip through between two balls in a lane, unless it is one to keep out of
        for g in 0..guns { r.next(); let place = if guns == 1 { 0.0 } else { g as f64 * 2.0 / (guns - 1) as f64 - 1.0 }; c.l.rollers.push(Roller { x: gx, z: gz, heading: gh, muzzle: [-0.8, place * (wide / 2.0 + 1.5), if place == 0.0 { 5.0 } else { 1.7 }], top: gtop, speed, gain: 0.9, period, phase: period * (start - g as f64 / guns as f64), lanes: lanes.clone(), guns: guns as i64, order: g as i64, arch: (place == 0.0).then_some(if guns == 1 { 9.4 } else { wide + 6.2 }) }) /* around the guns on both sides */ }
        top += rise;
        // a landing: somewhere to start again, then a paddle wheel or a jump
        if !up && n + 1 < count { c.go([1.9, 2.3, 2.7][d]); top -= 0.5 }
        c.checkpoint("landing", 5.2, wide * 0.85, top); c.style(Style::Painted);
        if split { for (d, q, r) in [(2.9, -1.7, 1.15), (3.6, 0.6, 1.15)] { let p = c.on(d, q); c.l.puddles.push(Puddle { x: p.x, z: p.z, top, r }) } } // spilt fondue where the wide side comes out
        match tier.then {
            After::Paddles => { let w = full * 0.8; let reach = w * 0.46; let len = reach * 2.0 + 1.4; c.wood("spin", len, w, top); c.style(Style::Painted); let (x, z) = (c.x - c.h.sin() * len / 2.0, c.z + c.h.cos() * len / 2.0); let omega = [0.9, 1.15, 1.4][d] * if pinball { 1.25 } else { 1.0 } * coin(&mut r); let phase = r.next() * PI; for k in 0..2 { c.l.sweepers.push(Sweeper { x, z, top, length: reach, omega, phase: phase + PI * k as f64 }) }
                let q = -omega.signum() * reach * 0.55; // the side where the beams turn the same way as the wheel rolls, so that it can ride between them
                c.weave(len, &[(0.0, 0.0), (len * 0.3, q), (len * 0.7, q), (len, 0.0)]) }
            After::Stairs => for _ in 0..6 { top -= 0.16; c.wood("step", 1.1, full * 0.4, top); c.style(Style::Painted) },
            After::Snake => { let turn = 0.9 * coin(&mut r); for q in [turn, -turn] { c.arc("bend", Mat::Wood, 5.4, q, full * 0.34, top) } }
            After::Curve | After::Nothing => {}
        }
        if tier.then != After::Nothing { let turn = [PI / 6.0, PI / 4.0, PI / 3.0][pick(&mut r, 3)] * coin(&mut r); if tier.then == After::Curve { c.arc("bend", Mat::Wood, 6.5, turn * 1.3, full * 0.5, top) } c.wood("landing", 3.0, full * 0.7, top); c.style(Style::Painted) }
    }
    c.l.finish = c.wood("finish", 9.0, 7.0, top); c.rail(Rail::Finish); c.done()
}
/// Curling stones over the ice just laid, one every `each` units.
fn stones_on(c: &mut Cursor, r: &mut Rng, t: &Tuning, k: f64, n: usize, each: f64, w: f64) { if n == 0 { return } let ([a, b], start) = (t.slide_period, r.next()); for i in 0..n { let p = c.on(each * (i as f64 + 0.8) + 0.4, 0.0); c.l.stones.push(Stone { x: p.x, z: p.z, top: p.y, heading: p.heading, amp: w / 2.0 - STONE_R - 0.06, period: (a + (b - a) * k) * 0.95, phase: 2.0 * PI * (start + 0.37 * i as f64) }) } }
fn coin(r: &mut Rng) -> f64 { if r.next() < 0.5 { 1.0 } else { -1.0 } }
fn shuffle<T>(r: &mut Rng, v: &mut [T]) { for i in (1..v.len()).rev() { v.swap(i, pick(r, i + 1)) } }
fn pick(r: &mut Rng, n: usize) -> usize { ((r.next() * n as f64) as usize).min(n - 1) }
/// The next deck may be a little higher or lower.
fn step(r: &mut Rng, top: f64) -> f64 { (top + r.next() * 0.35 - 0.1).max(0.0) }
fn bend(c: &mut Cursor, r: &mut Rng, t: &Tuning, top: f64, turn: f64) {
    let turn = if turn != 0.0 { turn } else { [PI / 4.0, PI / 3.0, PI / 2.0][pick(r, 3)] * coin(r) }; let radius = 5.0 + r.next() * 1.5; let w = 2.25 * t.width;
    if r.next() < 0.5 { c.arc("bend", Mat::Metal, radius, turn, w, top); c.style(Style::Grate) } else { c.arc("bend", Mat::Wood, radius, turn, w, top) }
}
fn metal_top(c: &mut Cursor, r: &mut Rng, length: f64, width: f64) {
    c.style(if r.next() < 0.25 { Style::HalfGrate } else { Style::Plates { across: (width / 1.7).round().max(1.0) as usize, along: (length / 2.0).round().max(1.0) as usize, chequered: r.next() < 0.6 } });
}
