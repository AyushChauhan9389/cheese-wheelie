//! Lists which seeds contain a part, without riding them: scan <part> <difficulty> <seed>...
use cheese_core::generate::*;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let d = Difficulty::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(&a[1])).expect("easy, normal or hard");
    for seed in &a[2..] { let c = MapCode::new(d, seed).expect("a usable seed"); if generate(&c).surfaces.iter().any(|s| s.id == a[0]) { print!("{seed} ") } }
}
