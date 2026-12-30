//! Random maps: always the same for a code, never crossing themselves, always jumpable, and finishable by the bot.
use cheese_core::{bot, camera::CHASE, generate::*, level::*, physics::*, stock::{self, STOCK}}; use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

/// Runs a check over many maps on a few threads per difficulty.
fn each(d: Difficulty, n: usize, check: impl Fn(&MapCode, Level) + Sync) {
    let next = AtomicUsize::new(0); let (next, check) = (&next, &check);
    std::thread::scope(|s| for _ in 0..3 { s.spawn(move || loop { let i = next.fetch_add(1, Ordering::Relaxed); if i >= n { return } let c = MapCode::random(d, i as u64 * 7919 + 1); check(&c, generate(&c)) }); });
}
/// Every corner of every deck, disc and log frame, with how far along the course it is.
fn sound(c: &MapCode, l: Level) {
    assert_eq!(format!("{:?}", l.surfaces), format!("{:?}", generate(c).surfaces), "{c} is not repeatable");
    assert!(l.checkpoints.len() >= 3 && l.checkpoints.len() < if l.plan == Plan::Gauntlet { 18 } else { 12 }, "{c}: {} checkpoints", l.checkpoints.len());
    // a point exactly on a rim may round to either side
    let whole = |s: &Surface| if matches!(s.motion, Motion::Flip { .. }) { Surface { motion: Motion::Still, ..*s } } else { *s }; let l = Level { surfaces: l.surfaces.iter().map(whole).collect(), ..l }; // not caught in the middle of a flip
    let ground = |x: f64, z: f64| [(0.0, 0.0), (0.03, 0.0), (-0.03, 0.0), (0.0, 0.03), (0.0, -0.03)].iter().find_map(|(a, b)| ground_at(&l, x + a, z + b, 1e9, false, 0.0, &[])); let under = |s: &Step| { let [x, z] = l.spot(s, 0.0); ground(x, z) };
    for s in &l.route { assert!(under(s).is_some(), "{c}: nothing to ride on at {} near {:?}", s.at, l.surfaces.iter().min_by(|a, b| (a.x - s.x).hypot(a.z - s.z).total_cmp(&(b.x - s.x).hypot(b.z - s.z))).map(|d| (d.id, d.kind, d.motion))) }
    for p in &l.checkpoints { assert!((ground(p.x, p.z).unwrap().y - p.y).abs() < 1e-9, "{c}: checkpoint is off its deck") }
    let end = l.route[l.route.len() - 1].at; for s in &l.route { if at_finish(&l, s.x, under(s).unwrap().y, s.z) { assert!(s.at > end - 9.0, "{c}: wins too early, at {}", s.at) } }
    assert!(l.route.iter().any(|s| at_finish(&l, s.x, l.finish.y, s.z)), "{c}: no way to win");
    // riding room: no posts in the way
    for s in l.route.iter().filter(|s| s.at > 1.0 && s.at < l.route[l.route.len() - 1].at - 1.0) { for p in &l.posts { assert!((s.x - p.pos[0]).hypot(s.z - p.pos[2]) > p.r + if p.barrel { 0.3 } else { 0.4 }, "{c}: post in the way at {}", s.at) } }
    for w in l.route.windows(2) {
        let gap = w[1].at - w[0].at; if gap < 0.6 { continue }
        let (from, to) = (under(&w[0]).unwrap(), under(&w[1]).unwrap()); let rise = to.y - from.y; let (up, gap): (f64, f64) = match l.surfaces.get(from.id as usize - 1) { Some(Surface { motion: Motion::Bounce { up }, kind: Kind::Box { length, .. }, .. }) => (*up, gap + length), _ => (5.6, gap) };
        // a hop leaves at 5.6 up against a pull of 15, a spring pad throws harder; 3.6 is an easy speed to reach on the shortest deck
        let air = (up + (up * up - 30.0 * rise).sqrt()) / 15.0;
        assert!(gap < 0.95 * 3.6 * air, "{c}: gap of {gap:.2} with a rise of {rise:.2} at {}", w[0].at);
    }
    // the camera passes under an arch even in the middle of a hop; the beam's underside is 1.25 below the muzzle
    for q in l.rollers.iter().filter(|q| q.muzzle[1] == 0.0) { assert!(q.muzzle[2] - 1.25 > CHASE.h + 5.6 * 5.6 / 30.0 + 0.5, "{c}: the camera hits an arch") }
    // balls keep rolling on the slope until they burst, without a jump on the way
    for q in &l.rollers { let (s, k) = q.heading.sin_cos(); for [side, reach] in &q.lanes { let mut last = q.top; for i in 1..=(reach / 0.2) as usize + 1 { let d = (i as f64 * 0.2).min(*reach); let y = l.floor(q.x + s * d + k * side, q.z - k * d + s * side).unwrap_or(f64::NAN); assert!((y - last).abs() < 0.3, "{c}: a ball leaves the slope after {d:.1} of {reach:.1}"); last = y } } }
    // nothing solid stands inside something else
    let tall: Vec<_> = l.posts.iter().filter(|p| !p.barrel && p.r > 0.2).collect(); for (i, a) in tall.iter().enumerate() { for b in &tall[..i] { let apart = (a.pos[0] - b.pos[0]).hypot(a.pos[2] - b.pos[2]); assert!(apart > a.r + b.r, "{c}: two gun stands overlap") } }
    // every shot is worth dodging: it goes most of the way down, and through nothing solid
    for q in &l.rollers { let (s, k) = q.heading.sin_cos(); assert!(!q.lanes.is_empty(), "{c}: a gun with nowhere to shoot"); for [side, reach] in &q.lanes { assert!(*reach > 4.5, "{c}: a ball stops after {reach:.1}");
        for b in &l.bumpers { let (dx, dz) = (b.x - q.x, b.z - q.z); let (along, across) = (dx * s - dz * k, dx * k + dz * s); assert!(along < 0.0 || along > *reach || (across - side).abs() > BALL_R + BUMPER_R, "{c}: a ball rolls through a bumper") } } }
    for q in &l.cannons { let (s, k) = q.heading.sin_cos(); for b in l.posts.iter().filter(|p| p.barrel) { let (dx, dz) = (b.pos[0] - q.x, b.pos[2] - q.z); let (along, across) = (dx * s - dz * k, dx * k + dz * s); assert!(along < 0.0 || along > q.reach || across.abs() > BLOB_R + b.r, "{c}: cheese flies through a barrel, {:.2} from its middle", across.abs()) } }
    // nobody is swept off a checkpoint
    for p in &l.checkpoints { for q in &l.sweepers { assert!((p.x - q.x).hypot(p.z - q.z) > q.length + 0.8, "{c}: a beam reaches a checkpoint") } }
    // a row of barrels has exactly one way through, and none along the edges
    for b in l.posts.iter().filter(|p| p.barrel) {
        let d = l.surfaces.iter().find(|s| ground_at(&Level { surfaces: vec![Surface { motion: Motion::Still, ..**s }], ..Default::default() }, b.pos[0], b.pos[2], 1e9, false, 0.0, &[]).is_some()).unwrap(); let (sn, co) = d.heading().sin_cos(); let side = (b.pos[0] - d.x) * co + (b.pos[2] - d.z) * sn;
        let shut: Vec<bool> = (0..=(d.width / 0.02) as usize).map(|i| { let q = i as f64 * 0.02 - d.width / 2.0 - side; let (x, z) = (b.pos[0] + co * q, b.pos[2] + sn * q); l.posts.iter().any(|p| p.barrel && (p.pos[0] - x).hypot(p.pos[2] - z) < p.r + 0.102) }).collect();
        let ways = shut.windows(2).filter(|w| w[0] && !w[1]).count(); let room = shut.iter().filter(|s| !**s).count() as f64 * 0.02; assert!(shut[1] && shut[shut.len() - 2] && ways == 1 && room > 0.45 && room < 1.5, "{c}: {ways} ways through the barrels, {room:.2} wide, edges {} {}", shut[1], shut[shut.len() - 2]);
    }
    // the route keeps clear of bumpers and blocks
    for s in &l.route { for b in &l.bumpers { assert!((s.x - b.x).hypot(s.z - b.z) > BUMPER_R + 0.35, "{c}: bumper in the way at {}", s.at) } for b in l.blocks.iter().filter(|b| b.wall == 0.0) { let (sn, co) = b.heading.sin_cos(); let (dx, dz) = (s.x - b.x, s.z - b.z); assert!((dx * sn - dz * co).abs() > b.along + 0.2 || (dx * co + dz * sn).abs() > b.across + 0.2, "{c}: block in the way at {}", s.at) } }
    // decks from different parts of the course keep apart, measured on the finished shapes rather than the generator's own route
    let corners: Vec<(usize, [f64; 2])> = l.surfaces.iter().enumerate().flat_map(|(i, s)| match s.kind {
        Kind::Box { length, heading, .. } | Kind::Ramp { length, heading, .. } => [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, 0.0)].map(|(a, b)| { let (f, r) = (a * length / 2.0, b * s.width / 2.0); (i, [s.x + heading.sin() * f + heading.cos() * r, s.z - heading.cos() * f + heading.sin() * r]) }).to_vec(),
        Kind::Arc { radius, h0, turn, .. } => (0..=8).flat_map(|k| [-0.5, 0.5].map(|e| { let h = h0 + turn * k as f64 / 8.0; let q = turn.signum() * (radius + e * s.width); (i, [s.x - h.cos() * q, s.z - h.sin() * q]) })).collect(),
    }).collect();
    for (i, a) in l.surfaces.iter().enumerate() { let own = Level { surfaces: vec![*a], ..Default::default() }; for (j, p) in &corners { if i.abs_diff(*j) > 1 { assert!(ground_at(&own, p[0], p[1], 1e9, false, 0.0, &[]).is_none(), "{c}: decks {i} and {j} overlap") } } }
}
#[test] fn easy_maps_are_sound() { each(Difficulty::Easy, 10_000, sound) }
#[test] fn normal_maps_are_sound() { each(Difficulty::Normal, 10_000, sound) }
#[test] fn hard_maps_are_sound() { each(Difficulty::Hard, 10_000, sound) }

fn finishable(d: Difficulty) { each(d, 60, |c, l| { let r = bot::ride(&Arc::new(l), 4); assert!(r.finished, "{c}: {r:?}") }) }
#[test] fn bot_finishes_easy() { finishable(Difficulty::Easy) }
#[test] fn bot_finishes_normal() { finishable(Difficulty::Normal) }
#[test] fn bot_finishes_hard() { finishable(Difficulty::Hard) }

#[test]
fn codes() {
    let c: MapCode = " hard-k7qf2m ".parse().unwrap(); assert_eq!(c.to_string(), "HARD-K7QF2M"); assert_eq!(c, MapCode::new(Difficulty::Hard, "K7QF2M").unwrap());
    for bad in ["", "HARD-", "HARD", "HARD-A B", "HARD-A-B", "NOPE-ABC", "HARD-ABCDEFGHIJKLM", "HARD-CAFÉ"] { assert!(bad.parse::<MapCode>().is_err(), "{bad:?}") }
    let l = |d| format!("{:?}", generate(&MapCode::new(d, "SAME").unwrap()).surfaces); assert_ne!(l(Difficulty::Easy), l(Difficulty::Hard));
}
/// Shared codes must keep meaning the same map. If this fails on purpose, raise `VERSION` and update the numbers.
#[test]
fn maps_have_not_changed() {
    let sum = |code: &str| { let l = generate(&code.parse().unwrap()); (l.surfaces.len(), (l.finish.x * 100.0).round() as i64, (l.finish.z * 100.0).round() as i64) };
    assert_eq!([sum("EASY-CHEESE"), sum("NORMAL-CHEESE"), sum("HARD-CHEESE")], GOLDEN);
}
const GOLDEN: [(usize, i64, i64); 3] = [(28, -3767, -12355), (37, -5502, -7521), (24, -8969, -7326)];
/// The maps that ship with the game: 20 different ones, each finishable.
#[test]
fn bot_finishes_every_stock_map() {
    assert_eq!(STOCK.len(), 20); assert!(STOCK.iter().all(|m| !stock::legacy(m.code.as_ref()) && stock::version(m.code.as_ref()) == VERSION)); let names: std::collections::HashSet<_> = STOCK.iter().map(|m| &m.name).collect(); assert_eq!(names.len(), 20);
    std::thread::scope(|s| for part in STOCK.chunks(5) { s.spawn(move || for m in part { let l = stock::level(m.code.as_ref()); if let Some(c) = &m.code { sound(c, generate(c)) } let r = bot::ride(&l, 4); assert!(r.finished && r.time > 20.0, "{}: {r:?}", m.name); assert!(m.path[0] == [0.0, 0.0] && m.path[m.path.len() - 1][1].abs() < 1e-9) }); });
}
/// Each official map is the only one of its kind, and no two look alike.
#[test]
fn every_stock_map_is_its_own_place() {
    let set = |f: &dyn Fn(&stock::Stock) -> String| STOCK.iter().map(f).collect::<std::collections::HashSet<_>>().len(); assert_eq!(set(&|m| m.plan.name().into()), 20); assert_eq!(set(&|m| format!("{:?}", stock::level(m.code.as_ref()).look)), 20); assert!(STOCK.iter().all(|m| m.plan != Plan::Trail));
    // every trap has one home; only the last map mixes them, and the three with slopes share bumpers and beams
    let mut homes: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    for m in STOCK.iter().filter(|m| m.plan != Plan::Gauntlet) { let l = stock::level(m.code.as_ref()); let slopes = matches!(m.plan, Plan::Climb | Plan::Rush | Plan::Pinball); let moves = |f: fn(&Motion) -> bool| l.surfaces.iter().any(|s| f(&s.motion));
        for (trap, here) in [("guns", !l.rollers.is_empty() && m.plan == Plan::Climb || !l.cannons.is_empty()), ("beams", !l.sweepers.is_empty() && !slopes), ("fans", !l.fans.is_empty()), ("logs", !l.pendulums.is_empty()), ("discs", !l.turntables.is_empty()), ("mousetraps", !l.traps.is_empty()), ("paws", l.presses.iter().any(|p| p.side != 0.0)), ("presses", l.presses.iter().any(|p| p.side == 0.0)), ("gates", !l.gates.is_empty()), ("barrels", l.posts.iter().any(|p| p.barrel)),
            ("ferries", moves(|m| matches!(m, Motion::Slide { .. }))), ("lifts", moves(|m| matches!(m, Motion::Lift { .. }))), ("belts", moves(|m| matches!(m, Motion::Belt { .. })) && m.plan != Plan::Press), ("crumbling", moves(|m| matches!(m, Motion::Crumble { .. }))), ("pads", moves(|m| matches!(m, Motion::Bounce { .. }))), ("ice", moves(|m| matches!(m, Motion::Slip { .. }))), ("flips", moves(|m| matches!(m, Motion::Flip { .. })))] { if here { homes.entry(trap).or_default().push(&m.name) } } }
    assert_eq!(homes.len(), 17); for (trap, maps) in &homes { assert_eq!(maps.len(), 1, "{trap} are on {maps:?}") }
}
#[test]
fn legacy_maps_are_told_apart() { let v = |c: &str| stock::version(Some(&c.parse().unwrap())); assert_eq!((stock::version(None), v("HARD-STILTON"), v("EASY-STILTON"), v("EASY-CHEDDAR")), (stock::LEGACY_VERSION, stock::LEGACY_VERSION, VERSION, VERSION)) }
/// Together the stock maps show off everything there is.
#[test]
fn stock_maps_cover_every_obstacle_and_mood() {
    let maps: Vec<_> = STOCK.iter().map(|m| stock::level(m.code.as_ref())).collect(); let has = |id: &str| maps.iter().any(|l| l.surfaces.iter().any(|s| s.id == id));
    for id in ["slider", "cracked", "sweep", "pad", "belt", "yard", "windy", "spiral", "step", "crest", "girder", "plank", "ramp", "bend", "range", "slick", "flip", "push", "traps", "paws", "press", "gates", "lift"] { assert!(has(id), "no stock map has a {id}") } assert!(maps.iter().any(|l| !l.turntables.is_empty()));
    for m in [Mood::Day, Mood::Dawn, Mood::Sunset, Mood::Overcast, Mood::Night] { assert!(STOCK.iter().any(|s| s.mood == m), "no stock map at {m:?}") }
}
/// What the server sends is exactly what was generated.
#[test]
fn layouts_survive_the_trip() {
    for m in STOCK.iter() { let l = stock::level(m.code.as_ref()); let sent = serde_json::to_string(&*l).unwrap(); let got = Level::read(sent.as_bytes()).expect("usable"); assert_eq!(serde_json::to_string(&got).unwrap(), sent, "{}", m.name); assert_eq!(format!("{:?}{:?}{:?}", got.surfaces, got.route, got.rollers), format!("{:?}{:?}{:?}", l.surfaces, l.route, l.rollers)) }
    assert!(Level::read(b"{}").is_none());
}
