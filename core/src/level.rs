//! Course layout, ported from js/level.js. Single source of truth for physics and visuals.
//! 1 unit = 10 cm, Y up. heading 0 faces -Z, positive turns right.
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::{Arc, LazyLock};
use serde::{Deserialize, Deserializer, Serialize};

pub const WHEEL_R: f64 = 0.55;
pub const WHEEL_HW: f64 = 0.17;
pub const SUN_DIR: [f64; 3] = [-0.6213, 0.4209, -0.6613];
pub const TURNTABLE_THICK: f64 = 0.3;
pub const BOSS_R: f64 = 0.28;
pub const BOSS_H: f64 = 0.1;
/// From the pivot down to the middle of a swinging log.
pub const LOG_LENGTH: f64 = 6.1;
pub const BOB_R: f64 = 0.42;
pub const BOB_HALF_THICK: f64 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mat { Wood, Metal }

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Kind {
    Box { length: f64, heading: f64, top: f64 },
    Ramp { length: f64, heading: f64, y0: f64, y1: f64 },
    /// `rise`: how much higher the far end is.
    Arc { radius: f64, h0: f64, turn: f64, top: f64, rise: f64 },
}
/// How the top of a deck is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style { Boards, Plank, Grate, Plates { across: usize, along: usize, chequered: bool }, HalfGrate, Girder, /// old boards about to give way
    Cracked, /// a spring pad
    Pad, /// only the frame: the belt itself moves
    Belt, /// smooth ice, or melted cheese
    Slick, /// a striped block that can be stood on either way up
    Block, /// smooth and brightly painted
    Painted }
/// What a deck does besides lying there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Motion { #[default] Still, /// back and forth along `dir`
    Slide { dir: [f64; 2], amp: f64, period: f64, phase: f64 }, /// up and down
    Lift { amp: f64, period: f64, phase: f64 }, /// carries whatever stands on it along its heading
    Belt { speed: f64 }, /// falls `hold` seconds after the first touch
    Crumble { hold: f64 }, /// throws the wheel up at this speed
    Bounce { up: f64 }, /// little grip: the wheel keeps sliding the way it was going; `cheese` only changes the look
    Slip { grip: f64, cheese: bool }, /// turns right over every `period` seconds
    Flip { period: f64, phase: f64 } }
/// How long a flipping block takes to turn, during which nothing can stand on it, and how long it shakes before.
pub const FLIP_TURN: f64 = 0.6; pub const FLIP_WARN: f64 = 0.9;
/// Rope railings and lantern posts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rail { None, Start, Sides, Finish }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Surface { #[serde(deserialize_with = "known")] pub id: Name, pub motion: Motion, pub style: Style, pub rail: Rail, pub mat: Mat, pub x: f64, pub z: f64, pub width: f64, pub thick: f64, pub kind: Kind }
impl Surface {
    pub fn heading(&self) -> f64 { match self.kind { Kind::Box { heading, .. } | Kind::Ramp { heading, .. } => heading, Kind::Arc { h0, .. } => h0 } }
    /// Its length along the middle.
    pub fn length(&self) -> f64 { match self.kind { Kind::Box { length, .. } | Kind::Ramp { length, .. } => length, Kind::Arc { radius, turn, .. } => radius * turn.abs() } }
    /// The point `d` along it and `q` to the right of the middle, with the way it runs there.
    pub fn on(&self, d: f64, q: f64) -> Spot { let k = d / self.length(); match self.kind {
        Kind::Arc { radius, h0, turn, top, rise } => { let (h, r) = (h0 + turn * k, turn.signum() * radius - q); Spot { x: self.x - h.cos() * r, y: top + rise * k, z: self.z - h.sin() * r, heading: h } }
        Kind::Box { heading, .. } | Kind::Ramp { heading, .. } => { let ((s, c), f) = (heading.sin_cos(), d - self.length() / 2.0); let y = match self.kind { Kind::Ramp { y0, y1, .. } => y0 + (y1 - y0) * k, Kind::Box { top, .. } | Kind::Arc { top, .. } => top }; Spot { x: self.x + s * f + c * q, y, z: self.z - c * f + s * q, heading } }
    } }
    /// How far a sliding deck is from its middle position.
    pub fn offset(&self, t: f64) -> [f64; 2] { if let Motion::Slide { dir, amp, period, phase } = self.motion { let k = amp * (2.0 * PI * t / period + phase).sin(); dir.map(|d| d * k) } else { [0.0; 2] } }
    /// How far a lift is above its middle position.
    pub fn rise(&self, t: f64) -> f64 { if let Motion::Lift { amp, period, phase } = self.motion { amp * (2.0 * PI * t / period + phase).sin() } else { 0.0 } }
    /// Seconds since a flipping block last began to turn.
    pub fn flip_age(&self, t: f64) -> Option<f64> { if let Motion::Flip { period, phase } = self.motion { Some((t + phase).rem_euclid(period)) } else { None } }
    /// The speed at which it carries things along.
    pub fn velocity(&self, t: f64) -> [f64; 2] { match self.motion {
        Motion::Slide { dir, amp, period, phase } => { let w = 2.0 * PI / period; let k = amp * w * (w * t + phase).cos(); dir.map(|d| d * k) }
        Motion::Belt { speed } => { let (s, c) = self.heading().sin_cos(); [s * speed, -c * speed] } _ => [0.0; 2],
    } }
}
/// A beam turning low over a deck, to be hopped over. Angles run from +X towards +Z.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Sweeper { pub x: f64, pub z: f64, pub top: f64, pub length: f64, pub omega: f64, pub phase: f64 }
impl Sweeper { pub fn angle(&self, t: f64) -> f64 { self.phase + self.omega * t } }
pub const BARREL_R: f64 = 0.36; pub const BARREL_H: f64 = 1.15; // a hop is 1.05 high
pub const SWEEP_H: f64 = 0.30; pub const SWEEP_R: f64 = 0.08;
/// A mousetrap lying on a deck. Rolling onto its plate sets it off, and the bar is over before any wheel gets away: steer past it, or hop.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Trap { pub x: f64, pub z: f64, pub top: f64, pub heading: f64 }
/// Half the length and width of a mousetrap, seconds from the touch to the snap, and until it is set again.
pub const TRAP_ALONG: f64 = 0.60; pub const TRAP_ACROSS: f64 = 0.50; pub const TRAP_WAIT: f64 = 0.10; pub const TRAP_SHUT: f64 = 2.4;
/// Slams down on a deck again and again. `along` and `across` are half sizes. `side`: 0 is a machine with a frame, 1 or -1 a cat's paw reaching in from the right or left.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Press { pub x: f64, pub z: f64, pub top: f64, pub heading: f64, pub along: f64, pub across: f64, pub period: f64, pub phase: f64, pub side: f64 }
/// How high it waits, and seconds for falling and lying still.
pub const PRESS_UP: f64 = 3.0; pub const PRESS_FALL: f64 = 0.15; pub const PRESS_STAY: f64 = 0.45;
impl Press {
    /// Seconds since it last let go.
    pub fn age(&self, t: f64) -> f64 { (t + self.phase).rem_euclid(self.period) }
    /// The room below it.
    pub fn gap(&self, t: f64) -> f64 { let a = self.age(t); let up = ((a - PRESS_FALL - PRESS_STAY) / 0.9).clamp(0.0, 1.0); PRESS_UP * if a < PRESS_FALL { 1.0 - (a / PRESS_FALL).powi(2) } else { up * up * (3.0 - 2.0 * up) } }
}
/// A fence across a deck with an opening that slides from side to side. `wide` and `open` are half sizes.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Gate { pub x: f64, pub z: f64, pub top: f64, pub heading: f64, pub wide: f64, pub open: f64, pub amp: f64, pub period: f64, pub phase: f64 }
pub const FENCE_H: f64 = 1.4; pub const FENCE_THICK: f64 = 0.13; // too high to hop over
impl Gate { /// The middle of the opening, to the right of the middle of the deck.
    pub fn slit(&self, t: f64) -> f64 { self.amp * (2.0 * PI * t / self.period + self.phase).sin() } }
/// A curling stone gliding from side to side over the ice, low enough to hop over.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Stone { pub x: f64, pub z: f64, pub top: f64, pub heading: f64, pub amp: f64, pub period: f64, pub phase: f64 }
pub const STONE_R: f64 = 0.36; pub const STONE_H: f64 = 0.34;
impl Stone { pub fn at(&self, t: f64) -> [f64; 2] { let k = self.amp * (2.0 * PI * t / self.period + self.phase).sin(); [self.x + self.heading.cos() * k, self.z + self.heading.sin() * k] } }
/// Blows across the course in gusts. `heading` is where the wind goes; the fan stands `back` behind the middle of its zone.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Fan { pub x: f64, pub z: f64, pub top: f64, pub heading: f64, pub half: f64, pub back: f64, pub force: f64, pub period: f64, pub phase: f64 }
impl Fan {
    /// 0 to 1: calm for a moment, then a gust.
    pub fn gust(&self, t: f64) -> f64 { let k = (0.5 + 0.9 * (2.0 * PI * t / self.period + self.phase).sin()).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }
    pub fn push(&self, x: f64, z: f64, t: f64) -> [f64; 2] {
        let (s, c) = self.heading.sin_cos(); let (dx, dz) = (x - self.x, z - self.z); let (along, across) = (dx * s - dz * c, dx * c + dz * s);
        if across.abs() > self.half || along < -self.back || along > self.back + 1.5 { return [0.0; 2] } let k = self.force * self.gust(t) * ((self.half - across.abs()) / 0.5).min(1.0); [s * k, -c * k]
    }
}
/// Scenery only: the wheel can never reach it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Balloon { pub at: [f64; 3], pub silk: usize, pub turn: f64 }
/// Lobs a blob of soft cheese across the course every `period` seconds. `heading` is where it shoots; the blob comes down `reach` away.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Cannon { pub x: f64, pub z: f64, pub top: f64, pub heading: f64, pub reach: f64, pub speed: f64, pub period: f64, pub phase: f64 }
pub const BLOB_R: f64 = 0.28; pub const MUZZLE: f64 = 0.8;
impl Cannon {
    /// Seconds since the last shot.
    pub fn age(&self, t: f64) -> f64 { (t + self.phase).rem_euclid(self.period) }
    /// Where the blob is, while it flies.
    pub fn blob(&self, t: f64) -> Option<[f64; 3]> { let k = self.age(t) * self.speed / self.reach; (k < 1.0).then(|| { let (s, c) = self.heading.sin_cos(); let d = k * self.reach; [self.x + s * d, self.top + MUZZLE * (1.0 - k) + 2.4 * k * (1.0 - k), self.z - c * d] }) }
}
/// What kind of place a course is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Plan { /// a mix of everything
    #[default] Trail, /// wide slopes upwards, under fire from above
    Climb, /// wide slopes downwards, chased from behind
    Rush, /// wide slopes downwards, full of bumpers
    Pinball, Belts, Ice, Bounce, Coaster, Ferries, Wind, Cats, Traps, Clock, Crumble, Logs, Press, Gates, Flip, Lifts, Barrels, /// one of each of the worst
    Gauntlet }
impl Plan {
    /// The kinds of place besides the mixed one.
    pub const THEMES: [Plan; 20] = { use Plan::*; [Barrels, Climb, Rush, Pinball, Belts, Ice, Bounce, Coaster, Ferries, Wind, Cats, Traps, Clock, Crumble, Logs, Press, Gates, Flip, Lifts, Gauntlet] };
    pub fn name(self) -> &'static str { match self { Plan::Trail => "Cheese Trail", Plan::Climb => "Cannon Climb", Plan::Rush => "Fondue Rush", Plan::Pinball => "Pinball", Plan::Belts => "Conveyor Works", Plan::Ice => "Frozen Dairy", Plan::Bounce => "Bouncy Castle", Plan::Coaster => "Cheese Coaster", Plan::Ferries => "Cloud Ferries", Plan::Wind => "Windy Heights", Plan::Cats => "Cat Country",
        Plan::Traps => "Mousetrap Alley", Plan::Clock => "Clockwork", Plan::Crumble => "Crumbling Cliffs", Plan::Logs => "Log Mill", Plan::Press => "Cheese Press", Plan::Gates => "Sliding Gates", Plan::Flip => "Flip Side", Plan::Lifts => "Lift Shafts", Plan::Barrels => "Barrel Cellar", Plan::Gauntlet => "The Gauntlet" } }
}
/// A springy post that throws the wheel back.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Bumper { pub x: f64, pub z: f64, pub top: f64 }
pub const BUMPER_R: f64 = 0.36; pub const BUMPER_H: f64 = 0.95;
/// A solid box on a slope. `along` and `across` are half sizes, `base` is the ground under its middle and `rise` the slope of that ground.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Block { pub x: f64, pub z: f64, pub heading: f64, pub along: f64, pub across: f64, pub base: f64, pub rise: f64, pub h: f64, /// a padded side wall: 1 or -1 is the side the course is on, seen along `heading`; 0 for a block that is crashed into
    pub wall: f64 }
/// Sends cheese balls rolling over a slope. Distances run from the slope's edge at (`x`, `z`) along `heading`; lanes are offsets to the right.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Roller { pub x: f64, pub z: f64, pub heading: f64, /// where the muzzle is: along, to the right, and height above the slope's edge
    pub muzzle: [f64; 3], pub top: f64, pub speed: f64, pub gain: f64, pub period: f64, pub phase: f64, /// offset, and how far a ball gets in that lane; from left to right
    pub lanes: Vec<[f64; 2]>, /// how many guns take turns over the lanes, and which of them this is
    pub guns: i64, pub order: i64, /// how far apart the legs of the arch it stands on are; None on a pedestal beside the slope
    pub arch: Option<f64> }
pub const BALL_R: f64 = 0.46;
/// How many balls of one cannon can be on their way at once.
pub const VOLLEY: usize = 4;
/// A big gun turns about a point this far behind its muzzle.
pub const PIVOT: f64 = 1.5;
impl Roller {
    /// Seconds since the shot `back` shots ago (0 is the latest), and its number.
    pub fn shot(&self, t: f64, back: usize) -> (f64, i64) { let k = (t + self.phase) / self.period; let n = k.floor() - back as f64; ((k - n) * self.period, n as i64) }
    /// The lane of a shot. The guns of a slope sweep it together, always in the same order.
    fn lane(&self, shot: i64) -> [f64; 2] { self.lanes[(shot * self.guns + self.order).rem_euclid(self.lanes.len() as i64) as usize] }
    /// How far a gun turns to the right for a shot.
    fn turn(&self, shot: i64) -> f64 { ((self.lane(shot)[0] - self.muzzle[1]) * 0.06).clamp(-0.3, 0.3) }
    /// Where it points now: soon after a shot it swings round to the next lane.
    pub fn aim(&self, t: f64) -> f64 { let (age, n) = self.shot(t, 0); let k = ((age - 0.3) / 0.6).clamp(0.0, 1.0); let k = k * k * (3.0 - 2.0 * k); self.turn(n) * (1.0 - k) + self.turn(n + 1) * k }
    /// Seen from above: x, z, how far it has rolled, and how much of its flight from the muzzle is over.
    pub fn track(&self, t: f64, back: usize) -> Option<[f64; 4]> {
        let (age, n) = self.shot(t, back); let [q, reach] = self.lane(n); let (ts, tc) = self.turn(n).sin_cos(); let mouth = [self.muzzle[0] - PIVOT * (1.0 - tc), self.muzzle[1] + PIVOT * ts];
        let d = self.speed * age + self.gain * age * age / 2.0; if d > reach { return None }
        let k = (age / 0.75).min(1.0); let ease = k * k * (3.0 - 2.0 * k); let (s, c) = self.heading.sin_cos(); let along = mouth[0] * (1.0 - ease) + d; let side = mouth[1] + (q - mouth[1]) * ease;
        Some([self.x + s * along + c * side, self.z - c * along + s * side, d, k])
    }
    /// Where that ball is and how far it has rolled.
    pub fn ball(&self, l: &Level, t: f64, back: usize) -> Option<([f64; 3], f64)> {
        let [x, z, d, k] = self.track(t, back)?; let floor = match l.floor(x, z) { Some(y) => y, None if k < 1.0 => self.top, None => return None }; let drop = self.top + self.muzzle[2]; Some(([x, if k < 1.0 { (drop - (drop - floor - BALL_R) * k * k).max(floor + BALL_R) } else { floor + BALL_R + 0.16 * ((d * 1.1).sin().abs()) }, z], d))
    }
}
/// Sticky cheese on a deck.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Puddle { pub x: f64, pub z: f64, pub top: f64, pub r: f64 }
/// The time of day and the paint, so that courses do not all look alike.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mood { #[default] Day, Dawn, Sunset, Overcast, Night }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look { pub mood: Mood, /// trim paint
    pub paint: [f64; 3], /// multiplies the colour of the boards
    pub wood: [f64; 3], /// the wide painted slopes
    pub floor: [f64; 3] }
impl Default for Look { fn default() -> Self { Look { mood: Mood::Day, paint: [0.80, 0.785, 0.74], wood: [1.0; 3], floor: [0.10, 0.42, 0.50] } } }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Turntable { #[serde(deserialize_with = "known")] pub id: Name, pub mat: Mat, pub x: f64, pub z: f64, pub top: f64, pub radius: f64, pub omega: f64 }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Pendulum { pub x: f64, pub z: f64, pub heading: f64, pub pivot_y: f64, pub length: f64, pub amp: f64, pub period: f64, pub phase: f64 }
impl Pendulum {
    pub fn angle(&self, t: f64) -> f64 { self.amp * ((2.0 * PI * t) / self.period + self.phase).sin() }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Spot { pub x: f64, pub y: f64, pub z: f64, pub heading: f64 }

/// Layouts from before some obstacle existed simply have none of it.
#[derive(Default, Serialize, Deserialize)] #[serde(default)]
pub struct Level { pub surfaces: Vec<Surface>, pub turntables: Vec<Turntable>, pub pendulums: Vec<Pendulum>, pub sweepers: Vec<Sweeper>, pub fans: Vec<Fan>, pub traps: Vec<Trap>, pub presses: Vec<Press>, pub gates: Vec<Gate>, pub stones: Vec<Stone>, pub plan: Plan, pub bumpers: Vec<Bumper>, pub blocks: Vec<Block>, /// solid things that are drawn as part of something else: ropes (as side walls), fans and gun platforms
    pub solids: Vec<Block>, pub rollers: Vec<Roller>, pub cannons: Vec<Cannon>, pub puddles: Vec<Puddle>, pub balloons: Vec<Balloon>, pub look: Look, pub checkpoints: Vec<Spot>, pub finish: Spot, /// Everything upright that the wheel can hit: railing and lantern posts, worked out from the surfaces, then barrels.
    pub posts: Vec<Pole>, /// the original course lets the wheel through railing posts, and its rides depend on it
    pub solid_posts: bool, /// The middle of the way from start to finish, about every half unit; none over gaps.
    pub route: Vec<Step> }
/// `half`: room needed to each side. `at`: distance from the start.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Step { pub x: f64, pub z: f64, pub half: f64, pub at: f64, /// the sliding deck it is on
    pub on: Option<usize> }
impl Level { /// Where a point of the route is at some moment.
    /// Height of the fixed decks and slopes under a point, without anything standing on them.
    pub fn floor(&self, x: f64, z: f64) -> Option<f64> { self.surfaces.iter().filter_map(|s| { let (Kind::Box { length, heading, .. } | Kind::Ramp { length, heading, .. }) = s.kind else { return None }; let (sn, c) = heading.sin_cos(); let (dx, dz) = (x - s.x, z - s.z); let (f, r) = (dx * sn - dz * c, dx * c + dz * sn); if f.abs() > length / 2.0 + 0.01 || r.abs() > s.width / 2.0 { return None } Some(match s.kind { Kind::Ramp { y0, y1, .. } => y0 + (y1 - y0) * (f / length + 0.5), Kind::Box { top, .. } => top, Kind::Arc { .. } => return None }) }).max_by(f64::total_cmp) }
    pub fn spot(&self, s: &Step, t: f64) -> [f64; 2] { let o = s.on.map_or([0.0; 2], |i| self.surfaces[i].offset(t)); [s.x + o[0], s.z + o[1]] } }
/// Under a name of its own, so that serde does not try to borrow it from the text it reads.
type Name = &'static str;
/// The names of decks only matter to tests and reports, so an unknown one is no problem.
fn known<'d, D: Deserializer<'d>>(d: D) -> Result<&'static str, D::Error> {
    const NAMES: [&str; 46] = ["gates", "lift", "paws", "press", "traps", "belt", "bend", "bend1", "bend2", "cracked", "crest", "deck", "deck1", "deck10", "deck11", "deck2", "deck3", "deck4", "deck5", "deck6", "deck7", "deck8", "deck8b", "deck9", "disc", "drumA", "drumB", "finish", "flip", "girder", "landing", "pad", "plank", "plank1", "ramp", "range", "slick", "slider", "slope", "spin", "spiral", "start", "step", "sweep", "windy", "yard"];
    let s = String::deserialize(d)?; Ok(NAMES.into_iter().find(|n| *n == s).unwrap_or("deck"))
}
impl Level { /// A course as sent by the server. None if it is damaged in a way that would crash the game.
    pub fn read(json: &[u8]) -> Option<Level> { serde_json::from_slice::<Level>(json).ok().filter(Level::usable) }
    pub fn usable(&self) -> bool { self.surfaces.len() > 1 && self.route.len() > 1 && !self.checkpoints.is_empty() && self.route.iter().all(|s| s.on.is_none_or(|i| i < self.surfaces.len())) && self.rollers.iter().all(|r| !r.lanes.is_empty() && r.period > 0.0 && r.guns > 0) && self.presses.iter().all(|p| p.period > 0.0) && self.gates.iter().all(|g| g.period > 0.0) && self.stones.iter().all(|s| s.period > 0.0) && self.cannons.iter().all(|c| c.period > 0.0 && c.speed > 0.0 && c.reach > 0.0) }
}

/// Lays a course piece by piece from where the last one ended.
pub(crate) struct Cursor { pub x: f64, pub z: f64, pub h: f64, pub at: f64, pub l: Level }
impl Cursor {
    pub fn new() -> Self {
        let mut c = Cursor { x: 0.0, z: 4.0, h: 0.0, at: 0.0, l: Level::default() };
        c.l.checkpoints.push(Spot { x: 0.0, y: 0.0, z: 1.5, heading: 0.0 }); c
    }
    /// Moves on without making the way any longer, for what is carried across.
    pub fn shift(&mut self, ahead: f64, right: f64) { let (s, c) = self.h.sin_cos(); self.x += s * ahead + c * right; self.z += s * right - c * ahead }
    pub fn go(&mut self, d: f64) { self.x += self.h.sin() * d; self.z -= self.h.cos() * d; self.at += d; }
    fn mark(&mut self, length: f64, half: f64, side: f64) {
        let n = (length / 0.5).ceil();
        for i in 0..=n as usize { let d = length * i as f64 / n; self.l.route.push(Step { x: self.x + self.h.sin() * d + self.h.cos() * side, z: self.z - self.h.cos() * d + self.h.sin() * side, half, at: self.at + d, on: None }) }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn deck(&mut self, id: &'static str, mat: Mat, length: f64, width: f64, top: f64, thick: f64, side: f64) -> Spot {
        let (f, r) = ([self.h.sin(), -self.h.cos()], [self.h.cos(), self.h.sin()]);
        let x = self.x + f[0] * length / 2.0 + r[0] * side;
        let z = self.z + f[1] * length / 2.0 + r[1] * side;
        self.l.surfaces.push(Surface { id, motion: Motion::Still, style: Style::Boards, rail: Rail::None, mat, x, z, width, thick, kind: Kind::Box { length, heading: self.h, top } });
        self.mark(length, width / 2.0, side); self.go(length);
        Spot { x, y: top, z, heading: self.h }
    }
    pub fn wood(&mut self, id: &'static str, length: f64, width: f64, top: f64) -> Spot { self.deck(id, Mat::Wood, length, width, top, 0.5, 0.0) }
    pub fn metal(&mut self, id: &'static str, length: f64, width: f64, top: f64) -> Spot { self.deck(id, Mat::Metal, length, width, top, 0.5, 0.0) }
    /// A wooden deck whose near end is a respawn point.
    pub fn checkpoint(&mut self, id: &'static str, length: f64, width: f64, top: f64) {
        let s = self.wood(id, length, width, top);
        let b = length / 2.0 - 0.95;
        self.l.checkpoints.push(Spot { x: s.x - s.heading.sin() * b, z: s.z + s.heading.cos() * b, ..s });
    }
    pub fn arc(&mut self, id: &'static str, mat: Mat, radius: f64, turn: f64, width: f64, top: f64) { self.climb(id, mat, radius, turn, width, top, 0.0) }
    /// A curve that ends `rise` higher than it starts.
    #[allow(clippy::too_many_arguments)]
    pub fn climb(&mut self, id: &'static str, mat: Mat, radius: f64, turn: f64, width: f64, top: f64, rise: f64) {
        let s = turn.signum();
        let (ax, az) = (self.x + self.h.cos() * s * radius, self.z + self.h.sin() * s * radius);
        self.l.surfaces.push(Surface { id, motion: Motion::Still, style: Style::Boards, rail: Rail::None, mat, x: ax, z: az, width, thick: 0.16, kind: Kind::Arc { radius, h0: self.h, turn, top, rise } });
        let (h0, n) = (self.h, (radius * turn.abs() / 0.5).ceil());
        for i in 0..=n as usize { let k = i as f64 / n; let h = h0 + turn * k; self.l.route.push(Step { x: ax - h.cos() * s * radius, z: az - h.sin() * s * radius, half: width / 2.0, at: self.at + radius * turn.abs() * k, on: None }) }
        self.at += radius * turn.abs(); self.h += turn;
        self.x = ax - self.h.cos() * s * radius;
        self.z = az - self.h.sin() * s * radius;
    }
    /// A deck that may curve or climb.
    #[allow(clippy::too_many_arguments)]
    pub fn bed(&mut self, id: &'static str, mat: Mat, length: f64, width: f64, top: f64, turn: f64, rise: f64) {
        if turn != 0.0 { self.climb(id, mat, length / turn.abs(), turn, width, top, rise); if mat == Mat::Metal { self.style(Style::Grate) } }
        else if rise != 0.0 { self.ramp(id, length, width, top, top + rise); if mat == Mat::Wood { self.l.surfaces.last_mut().expect("the ramp").mat = mat; self.style(Style::Boards) } }
        else { self.deck(id, mat, length, width, top, 0.5, 0.0); }
    }
    /// A point on the deck just laid.
    pub fn on(&self, d: f64, q: f64) -> Spot { self.l.surfaces.last().expect("a deck was just laid").on(d, q) }
    pub fn drum(&mut self, id: &'static str, mat: Mat, radius: f64, top: f64, omega: f64) {
        self.l.turntables.push(Turntable { id, mat, x: self.x + self.h.sin() * radius, z: self.z - self.h.cos() * radius, top, radius, omega });
        self.mark(2.0 * radius, radius, 0.0); self.go(2.0 * radius);
    }
    /// Takes the route past the middle of the disc just laid, at most `q` to the right of it.
    pub fn weave_disc(&mut self, radius: f64, q: f64) { let (s, c) = self.h.sin_cos(); let from = self.at - 2.0 * radius; for p in self.l.route.iter_mut().filter(|p| p.at > from) { let q = q * (PI * (p.at - from) / (2.0 * radius)).sin(); p.x += c * q; p.z += s * q } }
    pub fn ramp(&mut self, id: &'static str, length: f64, width: f64, y0: f64, y1: f64) {
        let (x, z) = (self.x + self.h.sin() * length / 2.0, self.z - self.h.cos() * length / 2.0);
        self.l.surfaces.push(Surface { id, motion: Motion::Still, style: Style::Plates { across: 1, along: 3, chequered: true }, rail: Rail::None, mat: Mat::Metal, x, z, width, thick: 0.16, kind: Kind::Ramp { length, heading: self.h, y0, y1 } });
        self.mark(length, width / 2.0, 0.0); self.go(length);
    }
    /// A girder with a swinging log every 3.8 units; each log is (swing, period, phase). Where it curves or climbs it is made of boards.
    pub fn logs(&mut self, id: &'static str, top: f64, turn: f64, rise: f64, logs: &[(f64, f64, f64)]) {
        let first = self.l.route.len(); let length = 6.4 + 3.8 * (logs.len() - 1) as f64;
        if turn == 0.0 && rise == 0.0 { self.deck(id, Mat::Metal, length, 1.8, top, 0.35, 0.0); self.style(Style::Girder) } else { self.bed(id, Mat::Wood, length, 2.0, top, turn, rise) }
        for (i, &(amp, period, phase)) in logs.iter().enumerate() { let p = self.on(3.3 + 3.8 * i as f64, 0.0); self.l.pendulums.push(Pendulum { x: p.x, z: p.z, heading: p.heading, pivot_y: p.y + 7.1, length: LOG_LENGTH, amp, period, phase }) }
        for s in &mut self.l.route[first..] { s.half = 3.7 } // the frames the logs hang from
    }
    /// A deck that slides from side to side, or `ahead` and back.
    #[allow(clippy::too_many_arguments)]
    pub fn slider(&mut self, mat: Mat, length: f64, width: f64, top: f64, ahead: bool, amp: f64, period: f64, phase: f64) {
        let first = self.l.route.len(); self.deck("slider", mat, length, width, top, 0.4, 0.0); let i = self.l.surfaces.len() - 1; self.motion(Motion::Slide { dir: if ahead { [self.h.sin(), -self.h.cos()] } else { [self.h.cos(), self.h.sin()] }, amp, period, phase });
        for s in &mut self.l.route[first..] { s.on = Some(i); s.half += amp }
    }
    /// Rows of barrels from edge to edge of the deck just laid, each with a single opening. `rows` holds the distance from the near edge and
    /// a number from 0 to 1 that picks the opening; it is never where the last one was. The route goes through the openings.
    pub fn barrels(&mut self, length: f64, width: f64, rows: &[(f64, f64)]) {
        const TIGHT: f64 = 0.90; let edge = width / 2.0 - 0.42;
        let shut = ((2.0 * edge - 1.55) / TIGHT).floor().max(0.0) as usize; let open = 2.0 * edge - TIGHT * shut as f64; // so many narrow spaces, and one wide enough to ride through
        let mut last = usize::MAX; let mut knots = vec![(0.0, 0.0)];
        for &(d, luck) in rows {
            let free: Vec<usize> = (0..=shut).filter(|&i| i != last || shut == 0).collect(); last = free[((luck * free.len() as f64) as usize).min(free.len() - 1)];
            let mut q = -edge; for i in 0..shut + 2 { let p = self.on(d, q); self.l.posts.push(Pole { pos: [p.x, p.y + BARREL_H / 2.0, p.z], r: BARREL_R, h: BARREL_H, barrel: true }); if i == last { for e in [-0.5, 0.5] { knots.push((d + e, q + open / 2.0)) } } q += if i == last { open } else { TIGHT } }
        }
        knots.push((length, 0.0)); self.weave(length, &knots);
    }
    /// Bends the route over the last `length` units through these (distance, offset to the right) points.
    pub fn weave(&mut self, length: f64, knots: &[(f64, f64)]) {
        let from = self.at - length; let deck = *self.l.surfaces.last().expect("a deck was just laid");
        for p in self.l.route.iter_mut().filter(|p| p.at > from && p.at < from + length) { let d = p.at - from; let (s, c) = deck.on(d, 0.0).heading.sin_cos(); let w = knots.windows(2).find(|w| d <= w[1].0).map_or([(0.0, 0.0); 2], |w| [w[0], w[1]]); let k = (1.0 - (PI * (d - w[0].0) / (w[1].0 - w[0].0).max(1e-6)).cos()) / 2.0; let q = w[0].1 + (w[1].1 - w[0].1) * k; p.x += c * q; p.z += s * q }
    }
    pub fn motion(&mut self, m: Motion) { self.l.surfaces.last_mut().expect("a deck was just laid").motion = m }
    pub fn style(&mut self, s: Style) { self.l.surfaces.last_mut().expect("a deck was just laid").style = s }
    pub fn rail(&mut self, r: Rail) { self.l.surfaces.last_mut().expect("a deck was just laid").rail = r }
    pub fn done(mut self) -> Level { let barrels = std::mem::replace(&mut self.l.posts, crate::decks::posts(&self.l.surfaces)); self.l.posts.extend(barrels); if self.l.solid_posts { solidify(&mut self.l) } self.l }
}

/// Makes everything that looks solid solid, besides railing posts and barrels.
fn solidify(l: &mut Level) {
    let mut post = |x: f64, z: f64, r: f64, low: f64, high: f64| l.posts.push(Pole { pos: [x, (low + high) / 2.0, z], r, h: high - low, barrel: false });
    let f = l.finish; for q in [-1.0, 1.0] { let q = q * crate::props::GATE_X; post(f.x + f.heading.cos() * q, f.z + f.heading.sin() * q, 0.11, f.y, f.y + crate::props::GATE_H) }
    for p in &l.pendulums { for q in [-3.42, 3.42] { post(p.x + p.heading.cos() * q, p.z + p.heading.sin() * q, 0.11, p.pivot_y - 7.6, p.pivot_y + 0.3) } }
    for q in &l.rollers { let (s, c) = q.heading.sin_cos(); let [a, side, up] = q.muzzle; let a = a - PIVOT; let mut at = |side: f64, r: f64, low: f64, high: f64| post(q.x + s * a + c * side, q.z - c * a + s * side, r, q.top + low, q.top + high);
        if let Some(w) = q.arch { for e in [-w / 2.0, w / 2.0] { at(e, 0.3, -0.6, up - 0.95) } } else { at(side, 1.17, -1.6, up + 0.6) } }
    for q in l.presses.iter().filter(|q| q.side == 0.0) { for e in [-1.0, 1.0] { let e = e * (q.across + 0.45); post(q.x + q.heading.cos() * e, q.z + q.heading.sin() * e, 0.16, q.top - 0.5, q.top + PRESS_UP + 1.9) } }
    l.solids = crate::decks::ropes(&l.surfaces); let solid = |x: f64, z: f64, heading: f64, along: f64, across: f64, base: f64, h: f64| Block { x, z, heading, along, across, base, rise: 0.0, h, wall: 0.0 };
    l.solids.extend(l.fans.iter().map(|f| solid(f.x - f.heading.sin() * f.back, f.z + f.heading.cos() * f.back, f.heading, 0.22, 1.1, f.top, 2.25)));
    l.solids.extend(l.cannons.iter().map(|q| solid(q.x - q.heading.sin() * 0.8, q.z + q.heading.cos() * 0.8, q.heading, 1.15, 1.2, q.top, 1.1)));
}

/// The original hand-made course.
pub static CLASSIC: LazyLock<Arc<Level>> = LazyLock::new(|| Arc::new(classic(true)));
/// Not `solid`: as in the web game, where posts could be ridden through.
pub fn classic(solid: bool) -> Level {
    use Mat::*;
    let plates = |across, along, chequered| Style::Plates { across, along, chequered };
    let mut c = Cursor::new(); c.l.solid_posts = solid;
    c.wood("deck1", 14.0, 8.0, 0.0); c.rail(Rail::Start); c.go(1.2);
    c.wood("deck2", 4.5, 6.5, 0.15); c.go(1.5);
    c.metal("deck3", 4.0, 5.0, 0.35); c.style(plates(3, 2, true)); c.go(1.5);
    c.checkpoint("deck4", 5.0, 6.0, 0.5);
    c.deck("plank1", Wood, 9.0, 1.3, 0.5, 0.18, 0.0); c.style(Style::Plank);
    c.arc("bend1", Metal, 5.0, FRAC_PI_2, 2.3, 0.5); c.style(Style::Grate);
    c.checkpoint("deck5", 5.0, 6.0, 0.5); c.rail(Rail::Sides); c.go(1.4);
    c.deck("deck6", Metal, 3.0, 3.4, 0.7, 0.5, 0.8); c.style(plates(2, 2, false)); c.go(1.4);
    c.deck("deck7", Wood, 3.0, 3.4, 0.95, 0.5, -0.8); c.go(1.4);
    c.checkpoint("deck8", 3.2, 3.6, 1.2);
    c.arc("bend2", Wood, 6.0, -FRAC_PI_2, 2.2, 1.2);
    c.metal("deck8b", 2.5, 3.2, 1.2); c.style(Style::HalfGrate); c.go(1.1);
    c.drum("drumA", Metal, 2.3, 1.2, 0.35); c.go(1.1);
    c.drum("drumB", Wood, 2.1, 1.25, -0.42); c.go(1.1);
    c.checkpoint("deck9", 3.4, 4.2, 1.3);
    c.logs("girder", 1.3, 0.0, 0.0, &[(0.42, 3.3, 0.0), (0.44, 2.9, 1.7), (0.46, 2.6, 3.6)]);
    c.checkpoint("deck10", 4.0, 4.0, 1.3);
    c.ramp("ramp", 4.0, 1.9, 1.3, 2.2); c.go(2.2);
    c.l.finish = c.wood("deck11", 9.0, 7.0, 1.9); c.rail(Rail::Finish);
    c.done()
}

/// An upright cylinder the wheel can hit; `pos` is its middle.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Pole { pub pos: [f64; 3], pub r: f64, pub h: f64, pub barrel: bool }
