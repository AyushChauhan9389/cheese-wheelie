//! Rides a few maps of one kind and prints each as it is done: kinds <climb|rush|press|...|trail> [maps per difficulty] [clumsy]
use cheese_core::{bot, generate::*, level::*}; use std::{sync::{Arc, Mutex}, time::Instant};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let want = Plan::THEMES.iter().copied().find(|p| format!("{p:?}").eq_ignore_ascii_case(&a[0])).unwrap_or(Plan::Trail); let n: usize = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(3); let clumsy = a.iter().any(|s| s == "clumsy");
    let jobs: Vec<MapCode> = Difficulty::ALL.into_iter().flat_map(|d| (0..).map(move |i| MapCode::new(d, &format!("K{i}")).unwrap()).filter(|c| plan(c) == want).take(n)).collect(); let next = Mutex::new(jobs.into_iter());
    std::thread::scope(|s| for _ in 0..std::env::var("THREADS").ok().and_then(|n| n.parse().ok()).unwrap_or(4) { s.spawn(|| loop {
        let Some(c) = next.lock().unwrap().next() else { return }; let l = Arc::new(generate(&c)); let t = Instant::now(); let r = if clumsy { bot::ride_with(&l, 15, bot::Hands::human(3)) } else { bot::ride(&l, 4) };
        println!("{c}: {} {:.0} s, {} falls, reached {:.0} of {:.0}, thought for {:.1} s {:?}", if r.finished { "finished" } else { "GAVE UP" }, r.time, r.falls, r.at, r.length, t.elapsed().as_secs_f64(), r.trouble);
    }); });
}
