//! The 20 maps that come with the game, one of every kind of place, easiest first; and what the 20 before them were called.
use crate::{generate::*, level::*}; use std::sync::{Arc, LazyLock};

pub struct Stock { pub name: String, pub difficulty: Difficulty, /// None is the original course
    pub code: Option<MapCode>, pub mood: Mood, pub plan: Plan, /// seen from above, start at the left and finish at the right, about one point per unit
    pub path: Vec<[f64; 2]> }
/// Each name is also its seed, and each map the only official one of its kind.
const MAPS: [(Difficulty, &[(&str, Plan)]); 3] = [
    (Difficulty::Easy, &[("Cheddar", Plan::Belts), ("Burrata", Plan::Ice), ("Ricotta", Plan::Bounce), ("Edam", Plan::Coaster), ("Provolone", Plan::Barrels)]),
    (Difficulty::Normal, &[("Emmental", Plan::Pinball), ("Feta", Plan::Wind), ("Colby", Plan::Cats), ("Pecorino", Plan::Press), ("Limburger", Plan::Traps), ("Havarti", Plan::Ferries), ("Munster", Plan::Flip), ("Raclette", Plan::Rush), ("Appenzell", Plan::Climb), ("Paneer", Plan::Logs)]),
    (Difficulty::Hard, &[("Parmesan", Plan::Gates), ("Caerphilly", Plan::Crumble), ("Epoisses", Plan::Lifts), ("Taleggio", Plan::Clock), ("Cheshire", Plan::Gauntlet)]),
];
/// The generator that made the official maps before these. It is gone, but the server keeps their layouts and times.
pub const LEGACY_VERSION: u32 = 5;
/// All but the original course, which is one of them too.
const LEGACY: [(Difficulty, &[&str]); 3] = [
    (Difficulty::Easy, &["Brie", "Mozzarella", "Quark", "Gouda", "Mascarpone"]),
    (Difficulty::Normal, &["Wensleydale", "Gjetost", "Leicester", "Cacio", "Halloumi", "Comte", "Manchego", "Jarlsberg", "Asiago"]),
    (Difficulty::Hard, &["Gorgonzola", "Reblochon", "Cabrales", "Stilton", "Roquefort"]),
];
pub fn legacy(code: Option<&MapCode>) -> bool { code.is_none_or(|c| LEGACY.iter().any(|l| l.0 == c.difficulty && l.1.iter().any(|n| n.eq_ignore_ascii_case(c.seed())))) }
/// The generator version that a map's layout, times and leaderboard belong to.
pub fn version(code: Option<&MapCode>) -> u32 { if legacy(code) { LEGACY_VERSION } else { VERSION } }
/// What kind of place an official map is; None for all other codes.
pub fn theme(code: &MapCode) -> Option<Plan> { MAPS.iter().find(|m| m.0 == code.difficulty)?.1.iter().find(|m| m.0.eq_ignore_ascii_case(code.seed())).map(|m| m.1) }
pub static STOCK: LazyLock<Vec<Stock>> = LazyLock::new(|| MAPS.iter().flat_map(|&(d, maps)| maps.iter().map(move |&(name, _)| {
    let code = Some(MapCode::new(d, name).expect("stock names are usable seeds"));
    let l = level(code.as_ref()); Stock { name: name.into(), difficulty: d, code, mood: l.look.mood, plan: l.plan, path: from_above(&l) }
})).collect());

/// The course for a code; None is the original one.
pub fn level(code: Option<&MapCode>) -> Arc<Level> { code.map_or_else(|| CLASSIC.clone(), |c| Arc::new(generate(c))) }

/// The line on a map card.
pub fn from_above(l: &Level) -> Vec<[f64; 2]> {
    let (a, b) = (l.route[0], l.route[l.route.len() - 1]); let (s, c) = (b.z - a.z).atan2(b.x - a.x).sin_cos();
    l.route.iter().step_by(2).chain([&b]).map(|p| { let (x, z) = (p.x - a.x, p.z - a.z); [x * c + z * s, z * c - x * s] }).collect()
}
