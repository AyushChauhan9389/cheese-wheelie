//! Finds out how steady the bot's hands must be to ride the original course like a person.
use cheese_core::{bot::*, level::*}; use std::sync::Mutex;
fn main() {
    let jobs: Vec<(f64, f64)> = [0.0, 0.04, 0.08, 0.12, 0.16].iter().flat_map(|&l| [0.0, 0.25, 0.5].map(|s| (l, s))).collect(); let out = Mutex::new(vec![]); let next = Mutex::new(0);
    std::thread::scope(|s| for _ in 0..8 { s.spawn(|| loop { let i = { let mut n = next.lock().unwrap(); *n += 1; *n - 1 }; if i >= jobs.len() * 3 { return } let (late, shake) = jobs[i / 3]; let r = ride_with(&CLASSIC, 12, Hands { late, shake, seed: i as u32, boost: false }); out.lock().unwrap().push((i / 3, r)) }); });
    let out = out.into_inner().unwrap(); for (j, (l, s)) in jobs.iter().enumerate() { let v: Vec<_> = out.iter().filter(|o| o.0 == j).map(|o| &o.1).collect(); println!("late {l:.2} shake {s:.2}: falls {:?}, time {:.0?} {:?}", v.iter().map(|r| r.falls).collect::<Vec<_>>(), v.iter().map(|r| r.time).collect::<Vec<_>>(), v[0].trouble.first()) }
}
