//! Lets the bot ride single maps and shows their guns: named <code>...
use cheese_core::{bot, generate::*}; use std::sync::Arc;
fn main() {
    std::thread::scope(|s| for code in std::env::args().skip(1) { s.spawn(move || { let l = Arc::new(generate(&code.parse().expect("a map code"))); let guns: Vec<_> = l.rollers.iter().filter(|q| q.order == 0).map(|q| format!("{} guns, {} lanes, {:.1} s", q.guns, q.lanes.len(), q.period)).collect(); let r = bot::ride(&l, 4); println!("{code}: finished {} in {:.0} s with {} falls | {guns:?}", r.finished, r.time, r.falls) }); });
}
