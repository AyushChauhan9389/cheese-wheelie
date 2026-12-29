//! Lets the bot ride random maps: ride [maps per difficulty] [easy|normal|hard]
use cheese_core::{bot, generate::*, level::*}; use std::{sync::{Arc, atomic::{AtomicUsize, Ordering}}, time::Instant};
fn main() {
    let n: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(40);
    let level = |l: &Arc<Level>, i: usize| bot::ride_with(l, 30, bot::Hands::human(i as u32 * 31 + 5));
    let c: Vec<_> = (0..4).map(|i| level(&CLASSIC, i)).collect(); println!("classic: {:.1} falls for clumsy hands", c.iter().map(|r| r.falls).sum::<usize>() as f64 / 4.0);
    let only = std::env::args().nth(2); for d in Difficulty::ALL.into_iter().filter(|d| only.as_ref().is_none_or(|o| d.name().eq_ignore_ascii_case(o))) {
        let next = AtomicUsize::new(0); let t = Instant::now(); let threads = std::env::var("THREADS").ok().and_then(|n| n.parse().ok()).unwrap_or(6);
        let clumsy = std::sync::Mutex::new(vec![]); let all: Vec<(MapCode, bot::Report)> = std::thread::scope(|s| (0..threads).map(|_| s.spawn(|| { let mut out = vec![]; loop { let i = next.fetch_add(1, Ordering::Relaxed); if i >= n { return out } let c = MapCode::new(d, &format!("T{i}")).unwrap(); let l = Arc::new(generate(&c)); let r = bot::ride(&l, 4); if i % 2 == 0 { clumsy.lock().unwrap().push(level(&l, i)) } out.push((c, r)) } })).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect());
        let done: Vec<_> = all.iter().filter(|r| r.1.finished).collect(); let mean = |f: &dyn Fn(&bot::Report) -> f64| done.iter().map(|r| f(&r.1)).sum::<f64>() / done.len().max(1) as f64;
        println!("{}: {} of {n} finished, {} without a fall, {:.0} s and {:.0} units on average, in {:.1} s", d.name(), done.len(), done.iter().filter(|r| r.1.falls == 0).count(), mean(&|r| r.time), mean(&|r| r.length), t.elapsed().as_secs_f64());
        let k = clumsy.into_inner().unwrap(); let mut f: Vec<usize> = k.iter().map(|r| r.falls).collect(); f.sort(); let mut hurt = std::collections::BTreeMap::new(); for t in k.iter().flat_map(|r| &r.trouble) { *hurt.entry(t.0).or_insert(0) += 1 }
        println!("   clumsy hands: {:.1} falls a map (easiest tenth {}, middle {}, hardest tenth {}), {:.0} s, {} of {} finished, mostly at {hurt:?}", f.iter().sum::<usize>() as f64 / f.len() as f64, f[f.len() / 10], f[f.len() / 2], f[f.len() * 9 / 10], k.iter().map(|r| r.time).sum::<f64>() / k.len() as f64, k.iter().filter(|r| r.finished).count(), k.len());
        for p in [Plan::Trail, Plan::Climb, Plan::Rush] { let v: Vec<_> = all.iter().filter(|r| plan(&r.0) == p).collect(); if !v.is_empty() { println!("   {}: {} of {} finished, {:.1} falls for the steady bot, {:.0} s, {:.0} units", p.name(), v.iter().filter(|r| r.1.finished).count(), v.len(), v.iter().map(|r| r.1.falls).sum::<usize>() as f64 / v.len() as f64, v.iter().map(|r| r.1.time).sum::<f64>() / v.len() as f64, v.iter().map(|r| r.1.length).sum::<f64>() / v.len() as f64) } }
        let mut why = std::collections::BTreeMap::new(); for (_, r) in &all { for t in &r.trouble { *why.entry(format!("{t:?}")).or_insert(0) += 1 } } println!("   {why:?}");
        for (c, r) in all.iter().filter(|r| r.1.falls > 1).take(12) { println!("   {c}: {:.0} of {:.0} after {:.0} s", r.at, r.length, r.time) }
    }
}
