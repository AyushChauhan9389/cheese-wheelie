//! The 20 maps that come with the game: the original course and 19 seeds picked by hand, easiest first.
use crate::{generate::*, level::*}; use std::sync::{Arc, LazyLock};

pub struct Stock { pub name: String, pub difficulty: Difficulty, /// None is the original course
    pub code: Option<MapCode>, pub mood: Mood, pub plan: Plan, /// seen from above, start at the left and finish at the right, about one point per unit
    pub path: Vec<[f64; 2]> }
/// Each name is also its seed.
const NAMES: [(Difficulty, &[&str]); 3] = [
    (Difficulty::Easy, &["Brie", "Mozzarella", "Quark", "Gouda", "Mascarpone"]),
    (Difficulty::Normal, &["Classic", "Wensleydale", "Gjetost", "Leicester", "Cacio", "Halloumi", "Comte", "Manchego", "Jarlsberg", "Asiago"]),
    (Difficulty::Hard, &["Gorgonzola", "Reblochon", "Cabrales", "Stilton", "Roquefort"]),
];
pub static STOCK: LazyLock<Vec<Stock>> = LazyLock::new(|| NAMES.iter().flat_map(|&(d, names)| names.iter().map(move |&name| {
    let code = (name != "Classic").then(|| MapCode::new(d, name).expect("stock names are usable seeds"));
    let l = level(code.as_ref()); Stock { name: name.into(), difficulty: d, code, mood: l.look.mood, plan: l.plan, path: from_above(&l) }
})).collect());

/// The course for a code; None is the original one.
pub fn level(code: Option<&MapCode>) -> Arc<Level> { code.map_or_else(|| CLASSIC.clone(), |c| Arc::new(generate(c))) }

/// The line on a map card.
pub fn from_above(l: &Level) -> Vec<[f64; 2]> {
    let (a, b) = (l.route[0], l.route[l.route.len() - 1]); let (s, c) = (b.z - a.z).atan2(b.x - a.x).sin_cos();
    l.route.iter().step_by(2).chain([&b]).map(|p| { let (x, z) = (p.x - a.x, p.z - a.z); [x * c + z * s, z * c - x * s] }).collect()
}
