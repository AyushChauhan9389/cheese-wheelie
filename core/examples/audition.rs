//! Prints how named seeds turn out, to choose the stock maps from: audition <difficulty> <seed>...
use cheese_core::{bot, generate::*}; use std::sync::Arc;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let d = Difficulty::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(&a[0])).expect("easy, normal or hard");
    std::thread::scope(|s| for part in a[1..].chunks(a.len().div_ceil(5)) { s.spawn(move || for seed in part {
        let c = MapCode::new(d, seed).expect("a usable seed"); let l = Arc::new(generate(&c)); let r = bot::ride(&l, 4); let falls: usize = (0..4).map(|i| bot::ride_with(&l, 30, bot::Hands::human(i * 7 + 1)).falls).sum();
        let mut parts: Vec<&str> = l.surfaces.iter().map(|s| s.id).filter(|i| !["start", "deck", "finish"].contains(i)).collect(); if !l.turntables.is_empty() { parts.push("disc") } parts.sort(); parts.dedup();
        println!("{c}|{:.1}|{}|{}|{:.1} falls|{:.0}|{:?}|{}", r.time, r.falls, r.finished, falls as f64 / 4.0, r.length, l.look.mood, parts.join(" "));
    }); });
}
