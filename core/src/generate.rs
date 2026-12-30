//! Random courses. The same code always gives the same course, so a code is all that needs sharing.
use crate::{geo::Rng, level::*};
use std::{f64::consts::PI, fmt, str::FromStr};

/// Part of every map's random seed. Raise it when a change here alters existing maps.
pub const VERSION: u32 = 6;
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
    grip: [f64; 2], flip: [f64; 2], drift: [f64; 2], cannons: usize, shot: [f64; 2], reload: [f64; 2], /// seconds between slams, how far a gate's opening is wide and how long it takes, and how far lifts go
    slam: [f64; 2], open: f64, gate: [f64; 2], lift: [f64; 2] }
fn tuning(d: Difficulty) -> Tuning {
    match d {
        Difficulty::Easy => Tuning { twists: 1, rest: [4.4, 3.8], gap: [1.1, 1.5], width: 1.0, plank: [1.5, 1.2], spin: [0.28, 0.42], logs: 2, period: [3.6, 3.0],
            slide: [1.0, 1.4], slide_period: [5.4, 4.8], hold: [1.5, 1.25], sweep: [1.15, 1.35], bounce_gap: [2.4, 2.7], belt: [1.5, 1.9], barrel_gap: 4.2, wind: [2.2, 2.9],
            grip: [1.8, 1.5], flip: [5.4, 4.8], drift: [0.7, 0.9], cannons: 2, shot: [5.5, 6.2], reload: [3.7, 3.2], slam: [4.6, 4.0], open: 0.92, gate: [6.0, 5.2], lift: [0.22, 0.32] },
        Difficulty::Normal => Tuning { twists: 2, rest: [4.2, 3.6], gap: [1.4, 1.85], width: 0.79, plank: [1.08, 0.90], spin: [0.43, 0.58], logs: 4, period: [3.1, 2.5],
            slide: [1.3, 1.65], slide_period: [4.7, 4.1], hold: [1.22, 1.04], sweep: [1.4, 1.65], bounce_gap: [2.6, 2.9], belt: [1.8, 2.3], barrel_gap: 3.7, wind: [3.0, 3.9],
            grip: [1.4, 1.1], flip: [4.7, 4.1], drift: [1.0, 1.3], cannons: 2, shot: [6.5, 7.5], reload: [2.9, 2.5], slam: [3.8, 3.2], open: 0.80, gate: [5.2, 4.4], lift: [0.30, 0.40] },
        Difficulty::Hard => Tuning { twists: 3, rest: [4.0, 3.4], gap: [1.55, 2.0], width: 0.70, plank: [0.90, 0.74], spin: [0.50, 0.66], logs: 5, period: [2.7, 2.2],
            slide: [1.45, 1.75], slide_period: [4.5, 4.0], hold: [1.05, 0.88], sweep: [1.65, 1.9], bounce_gap: [2.75, 2.95], belt: [2.2, 2.7], barrel_gap: 3.3, wind: [3.8, 4.8],
            grip: [1.1, 0.9], flip: [4.1, 3.6], drift: [1.3, 1.7], cannons: 3, shot: [7.5, 8.8], reload: [2.5, 2.1], slam: [3.2, 2.7], open: 0.72, gate: [4.5, 3.8], lift: [0.36, 0.45] },
    }
}
/// Length of a spring pad. It throws on first touch, so the jump has to cross the pad as well as the gap.
const PAD: f64 = 1.2;
/// Upward speed off a spring pad.
pub const BOUNCE: f64 = 10.0;
#[derive(Clone, Copy, Debug, PartialEq)]
enum Twist { Wind, Gunfire, Barrels }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Section { Hops, Plank, Zigzag, Discs, Ramp, Logs, Ferry, Crumble, Sweep, Bounce, Belt, Slalom, Fan, Cannon, Ice, Flip, Push, Bend, SBend, Stairs, Hump, Climb, Traps, Paws, Press, Gates, Lifts }

/// What one course is made of. Three livelier obstacles are met one at a time, with something plain and a shape in between; then they come back, faster and combined with something else.
fn cast(r: &mut Rng, t: &Tuning) -> Vec<(Section, Option<Twist>)> {
    use Section::*;
    let mut lively = vec![Traps, Paws, Press, Gates, Lifts, Ferry, Crumble, Sweep, Bounce, Belt, Slalom, Fan, Cannon, Ice, Flip, Push, Discs, Logs];
    let mut plain = vec![Hops, Plank, Zigzag, Ramp]; let mut shapes = vec![Bend, SBend, Stairs, Hump, Climb];
    for bag in [&mut lively, &mut plain, &mut shapes] { shuffle(r, bag) }
    let mut between = [plain[0], shapes[0]]; shuffle(r, &mut between);
    let mut out: Vec<_> = [lively[0], between[0], lively[1], between[1], lively[2]].map(|s| (s, None)).to_vec();
    for &s in &lively[..t.twists] {
        let fits: &[Twist] = match s { Ferry | Crumble | Flip | Bounce | Lifts => &[Twist::Wind], /* not Discs: turning and blown sideways at once is a lottery */ Slalom | Belt => &[Twist::Wind, Twist::Gunfire], Ice => &[Twist::Wind, Twist::Gunfire, Twist::Barrels], Push => &[Twist::Gunfire, Twist::Barrels], Fan => &[Twist::Gunfire, Twist::Barrels], Cannon => &[Twist::Wind], _ => &[] };
        out.push((s, if fits.is_empty() { None } else { Some(fits[pick(r, fits.len())]) }))
    } out
}
fn look(r: &mut Rng) -> Look {
    use Mood::*; let mood = [Day, Day, Dawn, Sunset, Sunset, Overcast, Night][pick(r, 7)];
    let k = pick(r, 6); let paint = [[0.80, 0.785, 0.74], [0.72, 0.13, 0.09], [0.08, 0.42, 0.45], [0.88, 0.58, 0.10], [0.13, 0.24, 0.50], [0.30, 0.50, 0.22]][k];
    let wood = [[1.0; 3], [0.62, 0.52, 0.47], [1.12, 1.14, 1.16], [1.08, 0.80, 0.68], [0.80, 0.86, 0.90]][pick(r, 5)]; let floor = [[0.10, 0.45, 0.58], [0.92, 0.62, 0.22], [0.90, 0.42, 0.30], [0.16, 0.38, 0.62], [0.93, 0.66, 0.24], [0.80, 0.52, 0.62]][k]; Look { mood, paint, wood, floor }
}

/// What a kind of place is made of: its own obstacles, which come back again and again, what else is there, what leads from one to the next, and how it looks: sky, paint, boards and slopes.
struct Theme { own: &'static [Section], other: &'static [Section], links: &'static [Section], mood: Mood, paint: [f64; 3], wood: [f64; 3], floor: [f64; 3] }
fn theme(p: Plan) -> Theme {
    use Mood::*; use Section::*; let t = |own, other, links, mood, paint, wood, floor| Theme { own, other, links, mood, paint, wood, floor };
    const PLAIN: [f64; 3] = [1.0; 3]; const DARK: [f64; 3] = [0.62, 0.52, 0.47]; const PALE: [f64; 3] = [1.12, 1.14, 1.16]; const WARM: [f64; 3] = [1.08, 0.80, 0.68]; const COLD: [f64; 3] = [0.78, 0.86, 0.94]; const NONE: &[Section] = &[];
    match p {
        Plan::Trail => t(NONE, NONE, NONE, Day, [0.80, 0.785, 0.74], PLAIN, [0.10, 0.45, 0.58]),
        Plan::Climb => t(NONE, NONE, NONE, Sunset, [0.13, 0.24, 0.50], WARM, [0.93, 0.66, 0.24]),
        Plan::Rush => t(NONE, NONE, NONE, Dawn, [0.88, 0.40, 0.08], WARM, [0.92, 0.62, 0.22]),
        Plan::Pinball => t(NONE, NONE, NONE, Night, [0.62, 0.08, 0.42], COLD, [0.16, 0.14, 0.42]),
        Plan::Belts => t(&[Belt, Push], &[Ramp], &[Bend, Hops], Day, [0.90, 0.62, 0.06], PALE, [0.30, 0.32, 0.36]),
        Plan::Ice => t(&[Ice], &[Plank], &[Ramp, Hops], Overcast, [0.36, 0.66, 0.86], PALE, [0.70, 0.86, 0.95]),
        Plan::Bounce => t(&[Bounce], &[Hump], &[Hops, Ramp], Day, [0.86, 0.22, 0.46], PALE, [0.95, 0.55, 0.70]),
        Plan::Coaster => t(&[Hump, Climb], &[Ramp], &[SBend, Bend], Sunset, [0.74, 0.10, 0.08], PLAIN, [0.95, 0.75, 0.20]),
        Plan::Ferries => t(&[Ferry], &[Hops], &[Zigzag, Bend], Dawn, [0.24, 0.60, 0.62], PALE, [0.62, 0.80, 0.84]),
        Plan::Wind => t(&[Fan], &[Plank], &[Zigzag, Bend], Overcast, [0.80, 0.785, 0.74], COLD, [0.50, 0.60, 0.66]),
        Plan::Cats => t(&[Paws], &[Hops], &[SBend, Plank], Night, [0.92, 0.50, 0.10], WARM, [0.60, 0.30, 0.12]),
        Plan::Traps => t(&[Traps], &[Zigzag], &[Bend, Stairs], Dawn, [0.42, 0.30, 0.18], DARK, [0.55, 0.40, 0.26]),
        Plan::Clock => t(&[Discs, Sweep], &[Stairs], &[Bend, SBend], Sunset, [0.62, 0.44, 0.14], DARK, [0.50, 0.38, 0.16]),
        Plan::Crumble => t(&[Crumble], &[Plank], &[Stairs, Bend], Overcast, [0.36, 0.34, 0.32], DARK, [0.46, 0.42, 0.38]),
        Plan::Logs => t(&[Logs], &[Stairs], &[Bend, Hops], Day, [0.20, 0.42, 0.16], WARM, [0.40, 0.52, 0.24]),
        Plan::Press => t(&[Press], &[Plank], &[Bend, Stairs], Night, [0.78, 0.10, 0.06], DARK, [0.34, 0.34, 0.38]),
        Plan::Gates => t(&[Gates], &[Plank], &[Bend, Zigzag], Dawn, [0.30, 0.22, 0.56], COLD, [0.56, 0.50, 0.76]),
        Plan::Flip => t(&[Flip], &[Stairs], &[Bend, Ramp], Sunset, [0.06, 0.46, 0.42], PALE, [0.20, 0.62, 0.56]),
        Plan::Lifts => t(&[Lifts], &[Hops], &[Bend, Stairs], Overcast, [0.16, 0.28, 0.62], PLAIN, [0.30, 0.44, 0.70]),
        Plan::Barrels => t(&[Slalom], &[Zigzag], &[Bend, Ramp], Night, [0.56, 0.30, 0.12], WARM, [0.44, 0.26, 0.16]),
        Plan::Gauntlet => t(&[Paws, Cannon, Crumble, Press, Sweep, Gates, Traps, Discs], NONE, &[Bend, Hops], Night, [0.10, 0.10, 0.12], DARK, [0.40, 0.08, 0.06]),
    }
}
/// What makes a kind of place hard in its own way, beyond what every map of that difficulty has.
fn challenge(p: Plan, t: &mut Tuning) {
    let by = |v: &mut [f64; 2], k: f64| for x in v { *x *= k };
    match p {
        Plan::Coaster => t.width *= 0.58, // a track to race along, not a road
        Plan::Barrels => t.barrel_gap = (t.barrel_gap * 0.84).max(3.5), // rows so close that every turn starts before the last one ends
        Plan::Wind => { by(&mut t.wind, 1.6); by(&mut t.plank, 0.92); t.width *= 0.80 }
        Plan::Cats => by(&mut t.slam, 0.62),
        Plan::Press => by(&mut t.slam, 0.80),
        Plan::Gates => { by(&mut t.gate, 0.70); t.open -= 0.08 }
        Plan::Ferries => { by(&mut t.slide, 0.80); by(&mut t.slide_period, 1.12) }
        Plan::Logs => by(&mut t.period, 1.10),
        Plan::Lifts => { by(&mut t.lift, 1.08); by(&mut t.gate, 0.88) }
        Plan::Crumble => by(&mut t.hold, 1.12), // the chains are longer instead
        Plan::Gauntlet => { by(&mut t.slam, 0.85); by(&mut t.gate, 0.78); by(&mut t.reload, 0.9) }
        _ => {}
    }
    let least = if p == Plan::Cats { 2.3 } else { 2.6 }; for x in &mut t.slam { *x = x.max(least) } // the way below has to be open long enough to roll through
}
/// Its own obstacle four times, faster and faster, with something else after the first.
fn themed(r: &mut Rng, t: &Theme) -> Vec<(Section, Option<Twist>)> {
    let n = t.own.len().max(4); let bend = if r.next() < 0.5 { Section::Bend } else { Section::SBend }; let first = pick(r, 2); let mut out = vec![];
    for i in 0..n { out.push(t.own[i % t.own.len()]); if i + 1 == n { break } out.push(if (i + first).is_multiple_of(2) { bend } else { t.links[pick(r, t.links.len())] }); if i == 0 && let [o, ..] = t.other { out.push(*o); if first == 0 { out.push(t.links[1]) } } }
    out.into_iter().map(|s| (s, None)).collect()
}
/// The kind of place a code leads to; the same however often the layout has to be retried.
pub fn plan(code: &MapCode) -> Plan { crate::stock::theme(code).unwrap_or_else(|| { let mut r = Rng::new(hash(&format!("{VERSION}/{code}/plan"))); Plan::THEMES.get(pick(&mut r, Plan::THEMES.len() + 3)).copied().unwrap_or_default() }) }
/// The colours of the place; the sky is its own on official maps, and by luck on others.
fn dress(code: &MapCode, plan: Plan, lucky: Look) -> Look { if plan == Plan::Trail { return lucky } let t = theme(plan); Look { mood: if crate::stock::theme(code).is_some() { t.mood } else { lucky.mood }, paint: t.paint, wood: t.wood, floor: t.floor } }
pub fn generate(code: &MapCode) -> Level {
    let plan = plan(code);
    (0..).find_map(|attempt| { let l = match plan { Plan::Climb | Plan::Rush | Plan::Pinball => slopes(code, attempt, plan), _ => lay(code, attempt, plan) }; ((matches!(plan, Plan::Climb | Plan::Rush | Plan::Pinball) || varied(&l)) && clear(&l.route)).then_some(l) }).expect("some attempt always fits")
}
/// Not one long straight, and about as long as the original course.
fn varied(l: &Level) -> bool {
    let bends = l.surfaces.iter().filter(|s| matches!(s.kind, Kind::Arc { .. })).count();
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
    let order = if plan == Plan::Trail { cast(&mut r, &t) } else { themed(&mut r, &theme(plan)) }; let wide = if plan == Plan::Coaster { t.width } else { t.width.max(0.8) }; let count = order.len();

    c.wood("start", 14.0, 8.0, 0.0); c.rail(Rail::Start); c.go(t.gap[0]);
    let mut top = 0.1; c.wood("deck", 4.5, 6.5 * t.width.min(1.0), top);
    for (n, (section, twist)) in order.into_iter().enumerate() {
        let k = n as f64 / (count - 1) as f64; let begin = (c.l.route.len(), c.h, top);
        // mostly set by how far along the course we are, with some luck
        let at = |r: &mut Rng, [a, b]: [f64; 2]| a + (b - a) * (0.7 * k + 0.3 * r.next());
        let mut rest_length = at(&mut r, t.rest);
        match section {
            Hops | Zigzag => {
                let side = if section == Zigzag { 0.8 } else { 0.0 }; let mut q = coin(&mut r);
                for _ in 0..2 + pick(&mut r, 2) {
                    c.go(at(&mut r, t.gap)); top = step(&mut r, top);
                    let (len, w) = if side > 0.0 { (3.0 + r.next() * 0.6, 3.4 * t.width) } else { (3.6 + r.next(), (4.2 + r.next() * 1.4) * t.width) };
                    let metal = r.next() < 0.5; c.deck("deck", if metal { Mat::Metal } else { Mat::Wood }, len, w, top, 0.5, q * side); if metal { metal_top(&mut c, &mut r, len, w) }
                    q = -q;
                }
                c.go(at(&mut r, t.gap)); top = step(&mut r, top);
            }
            Plank => { let len = 7.0 + r.next() * 3.0; let w = at(&mut r, t.plank); c.deck("plank", Mat::Wood, len, w, top, 0.18, 0.0); c.style(Style::Plank) }
            Discs => for i in 0..2 {
                c.go(at(&mut r, t.gap).min(1.5)); let w = at(&mut r, t.spin) * coin(&mut r); let radius = 2.1 + r.next() * 0.3;
                c.drum("disc", if r.next() < 0.5 { Mat::Metal } else { Mat::Wood }, radius, top, w); if i == 1 { c.go(at(&mut r, t.gap).min(1.5)) }
            },
            Ramp => { c.ramp("ramp", 4.0, 1.9 * wide, top, top + 0.9); c.go((at(&mut r, t.gap) + 0.6).min(2.5)); top += 0.6; rest_length = 5.4 }
            Logs => {
                let n = if k < 0.4 { t.logs - 1 } else { t.logs };
                let logs: Vec<_> = (0..n).map(|_| (0.40 + 0.06 * r.next(), at(&mut r, t.period), r.next() * 2.0 * PI)).collect(); c.logs("girder", top, &logs)
            }
            Ferry => {
                for _ in 0..2 { c.go(at(&mut r, t.gap).min(1.5)); let (amp, period, phase) = (at(&mut r, t.slide), at(&mut r, t.slide_period), r.next() * 2.0 * PI); c.slider(if r.next() < 0.5 { Mat::Metal } else { Mat::Wood }, 3.4, 3.4 * wide.max(0.85), top, amp, period, phase); if c.l.surfaces.last().is_some_and(|s| s.mat == Mat::Metal) { metal_top(&mut c, &mut r, 3.4, 3.4 * wide.max(0.85)) } }
                c.go(at(&mut r, t.gap).min(1.5))
            }
            Crumble => {
                for _ in 0..3 + pick(&mut r, 2) { c.go(at(&mut r, t.gap) * 0.75); let hold = at(&mut r, t.hold); c.deck("cracked", Mat::Wood, 2.5, 2.5 * t.width, top, 0.2, 0.0); c.style(Style::Cracked); c.motion(Motion::Crumble { hold }) }
                c.go(at(&mut r, t.gap) * 0.75)
            }
            Sweep => {
                // the beam stays over its own deck, clear of anyone waiting next to it
                let w = 4.0 * wide.min(1.05); let reach = w + 0.2; let len = 2.0 * reach + 1.2; let metal = r.next() < 0.6; c.deck("sweep", if metal { Mat::Metal } else { Mat::Wood }, len, w, top, 0.5, 0.0); if metal { metal_top(&mut c, &mut r, len, w) }
                let q = coin(&mut r); let d = len / 2.0; let (s, co) = c.h.sin_cos(); let (back, side) = (len - d, q * (w / 2.0 + 0.2)); let omega = at(&mut r, t.sweep) * coin(&mut r); c.l.sweepers.push(Sweeper { x: c.x - s * back + co * side, z: c.z + co * back + s * side, top, length: reach, omega, phase: r.next() * 2.0 * PI })
            }
            // from pad to pad to pad: the landing has to be aimed while still in the air
            Bounce if plan == Plan::Bounce => { for i in 0..2 + (k > 0.5) as usize { if i > 0 { c.go(at(&mut r, t.bounce_gap) * 0.92); top += 0.2 } c.deck("pad", Mat::Metal, PAD, 2.3 * wide, top, 0.5, 0.0); c.style(Style::Pad); c.motion(Motion::Bounce { up: BOUNCE }) } c.go(at(&mut r, t.bounce_gap)); top += 0.3; rest_length = 5.0 }
            Bounce => { c.deck("pad", Mat::Metal, PAD, 2.6, top, 0.5, 0.0); c.style(Style::Pad); c.motion(Motion::Bounce { up: BOUNCE }); c.go(at(&mut r, t.bounce_gap)); top += 0.5 + r.next() * 0.3; rest_length = 5.8 }
            // the floor changes its mind halfway
            Belt if plan == Plan::Belts => { let (far, fast) = if code.difficulty == Difficulty::Easy { (2.0, 2.8) } else { (1.4, 2.5) }; /* a belt that runs backwards has to leave enough speed for the jump after it */ let mut q = coin(&mut r); for i in 0..2 + (k > 0.5) as usize { if i > 0 { c.go(at(&mut r, t.gap).min(far)) } let v = (at(&mut r, t.belt) * 1.4).min(fast); c.deck("belt", Mat::Metal, 4.4, 1.9 * wide, top, 0.4, 0.0); c.style(Style::Belt); c.motion(Motion::Belt { speed: v * q }); q = -q } }
            Belt => {
                let along = r.next() < 0.55; let v = at(&mut r, t.belt); c.deck("belt", Mat::Metal, 8.0, 2.6 * wide, top, 0.4, 0.0); c.style(Style::Belt); c.motion(Motion::Belt { speed: if along { v } else { -v } });
                if along { c.go((at(&mut r, t.gap) + 0.5).min(2.4)); rest_length = 5.0 }
            }
            Slalom => {
                let (more, room) = if plan == Plan::Barrels { (1, 5.8) } else { (0, 4.6) }; let n = 3 + more + (k > 0.6) as usize; let len = t.barrel_gap * (n + 1) as f64; let w = room * wide.max(0.9); c.wood("yard", len, w, top);
                let rows: Vec<_> = (0..n).map(|i| (t.barrel_gap * (i + 1) as f64, r.next())).collect(); c.barrels(len, w, top, &rows)
            }
            Fan => {
                let len = 9.0; let w = if twist == Some(Twist::Barrels) { 3.5 } else { 2.8 * t.width }; let metal = r.next() < 0.5; c.deck("windy", if metal { Mat::Metal } else { Mat::Wood }, len, w, top, 0.4, 0.0); if metal { metal_top(&mut c, &mut r, len, w) }
                let q = coin(&mut r); let (s, co) = c.h.sin_cos(); c.l.fans.push(crate::level::Fan { x: c.x - s * len / 2.0, z: c.z + co * len / 2.0, top, heading: c.h + q * PI / 2.0, half: 3.0, back: w / 2.0 + 1.5, force: at(&mut r, t.wind), period: 3.6 + r.next() * 1.4, phase: r.next() * 2.0 * PI });
                if twist == Some(Twist::Barrels) { let rows = [(2.6, r.next()), (6.2, r.next())]; c.barrels(len, w, top, &rows) }
            }
            Cannon => {
                let w = 4.0 * wide.min(1.05); let len = 5.5 + 4.0 * (t.cannons - 1) as f64; let first = c.l.route.len(); c.wood("range", len, w, top); for s in &mut c.l.route[first..] { s.half = 6.0 }
                let mut q = coin(&mut r); let (s, co) = c.h.sin_cos(); let (speed, period, start) = (at(&mut r, t.shot), at(&mut r, t.reload), r.next()); let back = 4.6; let reach = back + w * 0.32;
                for i in 0..t.cannons { let left = len - 2.75 - 4.0 * i as f64; let (cx, cz) = (c.x - s * left, c.z + co * left); // middle of the line of fire
                    c.l.cannons.push(crate::level::Cannon { x: cx - co * q * back, z: cz - s * q * back, top, heading: c.h + q * PI / 2.0, reach, speed, period, phase: period * (start + 0.5 * i as f64) });
                    let land = reach - back; c.l.puddles.push(Puddle { x: cx + co * q * land, z: cz + s * q * land, top, r: 0.75 }); q = -q }
            }
            // slabs that do not line up: the slide has to be planned one slab ahead
            Ice if plan == Plan::Ice => { let cheese = false; let mut q = coin(&mut r); for i in 0..3 { if i > 0 { c.go(at(&mut r, t.gap) * 0.65) } let g = at(&mut r, t.grip) * 0.8; c.deck("slick", Mat::Metal, 4.6, 3.1 * t.width.max(0.85), top, 0.5, if i > 0 { 0.75 * q } else { 0.0 }); c.style(Style::Slick); c.motion(Motion::Slip { grip: g, cheese }); q = -q } }
            Ice => {
                let cheese = r.next() < 0.5; let len = 9.0; let w = 3.9 * t.width.max(0.85); let g = at(&mut r, t.grip); c.deck("slick", Mat::Metal, len, w, top, 0.5, 0.0); c.style(Style::Slick); c.motion(Motion::Slip { grip: g, cheese });
                if twist == Some(Twist::Barrels) { let rows = [(5.0, r.next())]; /* one row: there is no turning quickly on ice */ c.barrels(len, w, top, &rows) } else if r.next() < 0.4 { c.go(at(&mut r, t.gap) * 0.8) }
            }
            Flip => {
                let period = at(&mut r, t.flip); let start = r.next();
                for i in 0..3 { c.go(at(&mut r, t.gap) * 0.7); c.deck("flip", Mat::Metal, 2.7, 2.7 * t.width.max(0.8), top, 0.3, 0.0); c.style(Style::Block); c.motion(Motion::Flip { period, phase: period * (start - 0.22 * i as f64) }) }
                c.go(at(&mut r, t.gap) * 0.7)
            }
            Push => { let mut q = coin(&mut r); for _ in 0..2 { let a = at(&mut r, t.drift); c.deck("push", Mat::Metal, 4.6, 4.8 * wide.min(1.1), top, 0.4, 0.0); c.style(Style::Belt); c.motion(Motion::Drift { accel: a * q }); if twist == Some(Twist::Barrels) { let rows = [(2.5, r.next())]; c.barrels(4.6, 4.8 * wide.min(1.1), top, &rows) } q = -q } }
            Traps => {
                let n = 3 + (k > 0.5) as usize; let w = 4.5 * wide.max(0.88); let row = 3.0; let len = row * (n + 1) as f64; c.wood("traps", len, w, top); let cols = (w / 1.3).floor() as usize; let each = w / cols as f64; let (s, co) = c.h.sin_cos(); let (x0, z0, h) = (c.x - s * len, c.z + co * len, c.h);
                let mut knots = vec![(0.0, 0.0)]; let mut last = usize::MAX; for i in 1..=n { let free: Vec<usize> = (0..cols).filter(|c| *c != last).collect(); last = free[pick(&mut r, free.len())]; let d = row * i as f64;
                    for col in 0..cols { let q = (col as f64 + 0.5) * each - w / 2.0; if col == last { for e in [-0.7, 0.7] { knots.push((d + e, q)) } } else { c.l.traps.push(Trap { x: x0 + s * d + co * q, z: z0 - co * d + s * q, top, heading: h + (r.next() - 0.5) * 0.24 }) } } }
                knots.push((len, 0.0)); c.weave(len, &knots)
            }
            Paws => {
                let n = 3 + (plan == Plan::Cats) as usize + (k > 0.6) as usize; let w = 3.7 * wide; let each = 3.6; let len = each * n as f64 + 0.6; let first = c.l.route.len(); c.wood("paws", len, w, top); for s in &mut c.l.route[first..] { s.half = 5.0 }
                let mut q = coin(&mut r); let (period, start) = (at(&mut r, t.slam), r.next()); let across = w * 0.32; for i in 0..n { let left = len - each * (i as f64 + 0.6); let (s, co) = c.h.sin_cos(); let side = q * (w / 2.0 - across); c.l.presses.push(crate::level::Press { x: c.x - s * left + co * side, z: c.z + co * left + s * side, top, heading: c.h, along: 0.62, across, period, phase: period * (start - 0.37 * i as f64), side: q }); q = -q }
            }
            Press => {
                let n = 2 + (k > 0.4) as usize; let w = 3.0 * wide; let each = 4.0; let len = each * n as f64 + 0.4; c.deck("press", Mat::Metal, len, w, top, 0.5, 0.0);
                if plan == Plan::Press { c.style(Style::Belt); c.motion(Motion::Belt { speed: -0.5 * at(&mut r, t.belt) }) } else { metal_top(&mut c, &mut r, len, w) } // a belt that drags the wheel back under the weights
                let (period, start) = (at(&mut r, t.slam), r.next()); for i in 0..n { let left = len - each * (i as f64 + 0.55); let (s, co) = c.h.sin_cos(); c.l.presses.push(crate::level::Press { x: c.x - s * left, z: c.z + co * left, top, heading: c.h, along: 0.80, across: w / 2.0 + 0.05, period, phase: period * (start - 0.40 * i as f64), side: 0.0 }) }
            }
            Gates => {
                let n = 2 + (k > 0.4) as usize; let w = 4.3 * wide; let each = 4.2; let len = each * n as f64 + 0.6; c.deck("gates", Mat::Metal, len, w, top, 0.5, 0.0); metal_top(&mut c, &mut r, len, w); let amp = (w / 2.0 - t.open - 0.2).min(0.95);
                let (period, start) = (at(&mut r, t.gate), r.next()); for i in 0..n { let left = len - each * (i as f64 + 0.6); let (s, co) = c.h.sin_cos(); c.l.gates.push(Gate { x: c.x - s * left, z: c.z + co * left, top, heading: c.h, wide: w / 2.0, open: t.open, amp, period, phase: 2.0 * PI * (start + 0.3 * i as f64) }) }
            }
            Lifts => {
                let (period, start) = (at(&mut r, t.gate), r.next());
                for i in 0..3 { c.go(at(&mut r, t.gap).min(1.4)); let amp = at(&mut r, t.lift); c.deck("lift", if i % 2 == 0 { Mat::Metal } else { Mat::Wood }, 3.2, 3.3 * wide.max(0.85), top, 0.4, 0.0); if i % 2 == 0 { metal_top(&mut c, &mut r, 3.2, 3.3 * wide.max(0.85)) } c.motion(Motion::Lift { amp, period, phase: 2.0 * PI * (start + 0.38 * i as f64) }) }
                c.go(at(&mut r, t.gap).min(1.4))
            }
            Bend => bend(&mut c, &mut r, &t, top),
            SBend => { let (turn, radius) = ((1.0 + r.next() * 0.35) * coin(&mut r), 4.6 + r.next()); let metal = r.next() < 0.5; for q in [1.0, -1.0] { c.arc("bend", if metal { Mat::Metal } else { Mat::Wood }, radius, turn * q, 2.25 * t.width, top); if metal { c.style(Style::Grate) } } }
            Climb => { let rise = if top < 1.4 { 1.2 } else { -1.2 }; let turn = (2.2 + r.next() * 0.75) * coin(&mut r); /* below half a circle, which is as far as ground_at can tell */ c.climb("spiral", Mat::Wood, 5.2 + r.next(), turn, 2.3 * t.width, top, rise); top += rise }
            Stairs => { let up = if top < 1.3 { 0.14 } else { -0.14 }; for _ in 0..7 { top += up; c.wood("step", 0.95, 2.6 * wide, top); } }
            // the crest is missing: over the top at full speed, and down on the far slope
            Hump if plan == Plan::Coaster => for i in 0..2 { let w = 2.1 * wide; c.ramp("ramp", 3.2, w, top, top + 0.8); c.go(at(&mut r, t.gap) + 0.8); c.ramp("crest", 3.4, w, top + 0.5, top); if i == 0 { c.wood("deck", 3.0, w, top); } }
            Hump => { let w = 2.1 * wide; c.ramp("ramp", 3.0, w, top, top + 0.8); c.metal("crest", 1.6, w, top + 0.8); c.style(Style::Plates { across: 1, along: 1, chequered: true }); c.ramp("ramp", 3.0, w, top + 0.8, top) }
        }
        // the twist: wind or gunfire across the middle of what was just laid
        if let Some(q) = twist && q != Twist::Barrels && begin.1 == c.h && let Some(&mid) = c.l.route.get((begin.0 + c.l.route.len()) / 2) {
            let last = c.l.route[c.l.route.len() - 1].at; let half = ((last - c.l.route[begin.0].at) / 2.0).clamp(2.0, 3.6); let wide = c.l.route[begin.0..].iter().map(|s| s.half).fold(0.0, f64::max).min(4.0); let side = coin(&mut r); let heading = c.h + side * PI / 2.0; let phase = r.next();
            if q == Twist::Wind { c.l.fans.push(crate::level::Fan { x: mid.x, z: mid.z, top: begin.2, heading, half, back: wide + 1.5, force: at(&mut r, t.wind) * 0.8, period: 3.4 + r.next(), phase: phase * 2.0 * PI }) }
            else { let (s, co) = heading.sin_cos(); let back = 4.6;
                let (f, g) = c.h.sin_cos(); let shut = |d: f64| c.l.posts.iter().any(|p| p.barrel && ((p.pos[0] - mid.x) * f - (p.pos[2] - mid.z) * g - d).abs() < 0.9); let d = [0.0, 1.0, -1.0, 1.5, -1.5, 2.0, -2.0].into_iter().find(|d| !shut(*d)).unwrap_or(0.0); let mid = Step { x: mid.x + f * d, z: mid.z - g * d, ..mid }; // between two rows of barrels
                let period = at(&mut r, t.reload); c.l.cannons.push(crate::level::Cannon { x: mid.x - s * back, z: mid.z + co * back, top: begin.2, heading, reach: back + wide * 0.6, speed: at(&mut r, t.shot), period, phase: period * phase }) }
            for s in &mut c.l.route[begin.0..] { s.half = s.half.max(wide + 2.5) }
        }
        // a place to catch your breath, and to start again from
        let width = (4.2 + r.next() * 1.2) * t.width.max(0.75);
        c.checkpoint("deck", rest_length, width, top); if rest_length > 4.8 && width > 4.0 { c.rail(Rail::Sides) }
        // turn a corner now and then, so courses do not run in a straight line
        if !matches!(section, Bend | SBend | Climb) && r.next() < 0.45 && n + 1 < count { bend(&mut c, &mut r, &t, top); c.wood("deck", 2.8, 4.0 * t.width, top); }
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
/// Wide slopes between flat landings. Balls keep to three lanes; bumpers stand between the lanes and blocks stop a lane.
fn slopes(code: &MapCode, attempt: u32, plan: Plan) -> Level {
    let mut r = Rng::new(hash(&format!("{VERSION}/{code}/{attempt}"))); let mut c = Cursor::new(); let lucky = look(&mut r); c.l.look = dress(code, plan, lucky); c.l.solid_posts = true; c.l.plan = plan; let d = code.difficulty as usize; let up = plan == Plan::Climb;
    let wide = [8.0, 7.2, 6.4][d]; let tiers = if up { 3 } else { 4 }; let rows = if up { [4, 5, 5][d] } else { [3, 4, 4][d] }; let pinball = plan == Plan::Pinball; let rows = rows + pinball as usize; let step = if up || pinball { 3.1 } else { 3.6 }; let rise = if up { [2.0, 2.5, 2.9][d] } else { -[1.7, 1.9, 2.1][d] * if pinball { 1.45 } else { 1.0 } };
    let mut top = if up { 0.0 } else { -rise * tiers as f64 + 0.4 }; c.l.checkpoints[0].y = top;
    c.wood("start", 14.0, 8.0, top); c.rail(Rail::Start);
    for n in 0..tiers {
        let length = step * rows as f64 + 2.6; let (x0, z0, h) = (c.x, c.z, c.h); let slope = rise / length; c.ramp("slope", length, wide, top, top + rise); c.style(Style::Painted);
        let (s, co) = h.sin_cos(); let put = |d: f64, q: f64| (x0 + s * d + co * q, z0 - co * d + s * q); let col = |i: i32| i as f64 * wide * 0.18; // five columns, -2 to 2; balls use the even ones
        for q in [-1.0, 1.0] { let (x, z) = put(length / 2.0, q * (wide / 2.0 + 0.10)); c.l.blocks.push(Block { x, z, heading: h, along: length / 2.0, across: 0.16, base: top + rise / 2.0, rise: slope, h: 0.62, wall: -q }) }
        let mut knots = vec![(0.0, 0.0)]; let mut line = 0i32; let mut stops: Vec<(i32, f64)> = vec![];
        for k in 0..rows {
            let d = step * (k as f64 + 0.75) + 0.4; let ground = top + slope * d; let bumper = |c: &mut Cursor, i: i32| { let (x, z) = put(d, col(i)); c.l.bumpers.push(Bumper { x, z, top: ground }) }; let crate_ = |c: &mut Cursor, i: i32| { let (x, z) = put(d, col(i)); c.l.blocks.push(Block { x, z, heading: h, along: 0.5, across: wide * 0.10, base: ground, rise: slope, h: 0.95, wall: 0.0 }) };
            let odd = line % 2 != 0; let next: Vec<i32> = if plan == Plan::Pinball && k % 2 == 1 { r.next(); for i in [-2, 0, 2] { bumper(&mut c, i) } vec![-1, 1] } else if k % 2 == 0 { bumper(&mut c, -1); bumper(&mut c, 1); if odd { vec![line - 1, line + 1] } else { vec![line] } }
                else if up && k == 3 { if r.next() < 0.6 { r.next(); } crate_(&mut c, -1); crate_(&mut c, 1); vec![line] } // close to the guns blocks stand between the lanes, so that no lane is safe
                else if r.next() < 0.6 { crate_(&mut c, 0); stops.push((0, d)); vec![-1, 1] }
                else { crate_(&mut c, -2); crate_(&mut c, 2); stops.push((-2, d)); stops.push((2, d)); vec![-1, 0, 1] };
            let near = next.iter().map(|i| (i - line).abs()).min().unwrap_or(0); let next: Vec<i32> = next.into_iter().filter(|i| (i - line).abs() == near).collect(); line = next[pick(&mut r, next.len())]; knots.push((d, col(line)));
        }
        knots.push((length, 0.0)); c.weave(length, &knots);
        // the guns: one, then two, then three, at the top of the slope and firing down it
        let guns = if plan == Plan::Pinball { 0 } else if up { n + 1 } else { 1 + (n > 1) as usize }; let speed = [4.6, 5.6, 6.6][d] + if up { 0.0 } else { 2.4 }; let period = [3.4, 2.7, 2.2][d] * (0.75 + 0.25 * guns as f64); let start = r.next(); let _ = (speed, start);
        let (gx, gz, gh, gtop) = if up { (c.x, c.z, h + PI, top + rise) } else { (x0, z0, h, top) };
        let lanes: Vec<[f64; 2]> = [-2, 0, 2].map(|i| { let blocked = stops.iter().filter(|s| s.0 == i).map(|s| if up { length - s.1 } else { s.1 }).fold(length + 0.5, f64::min); [col(i) * if up { -1.0 } else { 1.0 }, blocked - 0.6] }).to_vec();
        let mut lanes = lanes; lanes.retain(|l| l[1] > length * 0.45); lanes.sort_by(|a, b| a[0].total_cmp(&b[0])); // no shots that burst right in front of the gun
        let period = period.max(if up { [8.0, 7.5, 5.0] } else { [3.4, 2.7, 2.2] }[d] * guns as f64 / lanes.len() as f64); // always time to slip through between two balls in a lane
        for g in 0..guns { r.next(); let place = if guns == 1 { 0.0 } else { g as f64 * 2.0 / (guns - 1) as f64 - 1.0 }; c.l.rollers.push(Roller { x: gx, z: gz, heading: gh, muzzle: [-0.8, place * (wide / 2.0 + 1.5), if place == 0.0 { 5.0 } else { 1.7 }], top: gtop, speed, gain: 0.9, period, phase: period * (start - g as f64 / guns as f64), lanes: lanes.clone(), guns: guns as i64, order: g as i64, arch: (place == 0.0).then_some(if guns == 1 { 9.4 } else { wide + 6.2 }) }) /* around the guns on both sides */ }
        top += rise;
        // a landing: somewhere to start again, then a paddle wheel or a jump
        if !up && n + 1 < tiers { c.go([1.9, 2.3, 2.7][d]); top -= 0.5 }
        c.checkpoint("landing", 5.2, wide * 0.85, top); c.style(Style::Painted);
        if n + 1 < tiers {
            if up || plan == Plan::Pinball || r.next() < 0.4 { let w = wide * 0.8; let reach = w * 0.46; let len = reach * 2.0 + 1.4; c.wood("spin", len, w, top); c.style(Style::Painted); let (x, z) = (c.x - c.h.sin() * len / 2.0, c.z + c.h.cos() * len / 2.0); let omega = [0.9, 1.15, 1.4][d] * if pinball { 1.25 } else { 1.0 } * coin(&mut r); let phase = r.next() * PI; for k in 0..2 { c.l.sweepers.push(Sweeper { x, z, top, length: reach, omega, phase: phase + PI * k as f64 }) }
                let q = -omega.signum() * reach * 0.55; // the side where the beams turn the same way as the wheel rolls, so that it can ride between them
                c.weave(len, &[(0.0, 0.0), (len * 0.3, q), (len * 0.7, q), (len, 0.0)]) }
            let turn = [0.0, PI / 6.0, PI / 4.0, PI / 3.0][pick(&mut r, 4)] * coin(&mut r); if turn != 0.0 { let w = wide * 0.5; c.arc("bend", Mat::Wood, 6.5, turn, w, top); c.wood("landing", 3.0, wide * 0.7, top); c.style(Style::Painted) }
        }
    }
    c.l.finish = c.wood("finish", 9.0, 7.0, top); c.rail(Rail::Finish); c.done()
}
fn coin(r: &mut Rng) -> f64 { if r.next() < 0.5 { 1.0 } else { -1.0 } }
fn shuffle<T>(r: &mut Rng, v: &mut [T]) { for i in (1..v.len()).rev() { v.swap(i, pick(r, i + 1)) } }
fn pick(r: &mut Rng, n: usize) -> usize { ((r.next() * n as f64) as usize).min(n - 1) }
/// The next deck may be a little higher or lower.
fn step(r: &mut Rng, top: f64) -> f64 { (top + r.next() * 0.35 - 0.1).max(0.0) }
fn bend(c: &mut Cursor, r: &mut Rng, t: &Tuning, top: f64) {
    let turn = [PI / 4.0, PI / 3.0, PI / 2.0][pick(r, 3)] * if r.next() < 0.5 { 1.0 } else { -1.0 }; let radius = 5.0 + r.next() * 1.5; let w = 2.25 * t.width;
    if r.next() < 0.5 { c.arc("bend", Mat::Metal, radius, turn, w, top); c.style(Style::Grate) } else { c.arc("bend", Mat::Wood, radius, turn, w, top) }
}
fn metal_top(c: &mut Cursor, r: &mut Rng, length: f64, width: f64) {
    c.style(if r.next() < 0.25 { Style::HalfGrate } else { Style::Plates { across: (width / 1.7).round().max(1.0) as usize, along: (length / 2.0).round().max(1.0) as usize, chequered: r.next() < 0.6 } });
}
