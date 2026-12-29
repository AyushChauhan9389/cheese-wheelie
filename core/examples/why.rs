//! Shows what surrounds the places where the bot fails: why <code>
use cheese_core::{bot, generate::*}; use std::sync::Arc;
fn main() { for code in std::env::args().skip(1) { let l = Arc::new(generate(&code.parse().unwrap())); let r = bot::ride(&l, 4); println!("{code} {r:?}"); let c = bot::ride_with(&l, 30, bot::Hands::human(1)); let mut n = std::collections::BTreeMap::new(); for t in &c.trouble { *n.entry(format!("{t:?}")).or_insert(0) += 1 } println!("  clumsy: {n:?}"); for t in &l.turntables { println!("  {t:?}") }
    let mut last = 0.0; for s in &l.route { if s.at - last > 0.6 { println!("  gap {:.2} at {last:.1}", s.at - last) } last = s.at }
    for s in &l.surfaces { let at = l.route.iter().min_by(|a, b| (a.x - s.x).hypot(a.z - s.z).total_cmp(&(b.x - s.x).hypot(b.z - s.z))).unwrap().at; if s.motion != cheese_core::level::Motion::Still || !l.turntables.is_empty() { println!("  {at:.0} {} w{:.2} {:?} {:?}", s.id, s.width, s.kind, s.motion) } }
    for q in &l.sweepers { println!("  {q:?}") } for f in &l.fans { println!("  {f:?}") } } }
