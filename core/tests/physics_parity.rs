//! Replays rides recorded from the web game (tools/physics-trace.mjs) and expects the same motion and events.
use cheese_core::{level::*, physics::*};
#[derive(serde::Deserialize)]
struct Run { cp: usize, steps: Vec<[f64; 12]>, events: Vec<String> }

#[test]
fn matches_the_web_game() {
    let runs: Vec<Run> = serde_json::from_str(include_str!("data/physics.json")).unwrap();
    let mut worst = 0.0f64; let course = std::sync::Arc::new(classic(false));
    for (n, run) in runs.iter().enumerate() {
        let mut r = Ride::new(course.clone()); r.reset(course.checkpoints[run.cp]);
        for (i, s) in run.steps.iter().enumerate() {
            r.step(1.0 / 120.0, Input { lean: s[0], throttle: s[1], jump: s[2] == 1.0, boost: false });
            for (k, got) in [r.x, r.y, r.z, r.heading, r.v, r.vy, r.lean, r.lean_rate, r.roll].into_iter().enumerate() {
                let d = (got - s[3 + k]).abs(); worst = worst.max(d);
                assert!(d < 1e-6, "run {n} step {i} value {k}: {got} vs {}", s[3 + k]);
            }
        }
        let ev: Vec<String> = r.events.iter().filter(|e| !matches!(e, Event::Thrill(_))).map(|e| match e {
            Event::Crash(c) => format!("crash:{}", format!("{c:?}").to_lowercase()), Event::Hop(_) => "hop".into(), Event::Land { .. } => "land".into(), Event::Bump => "bump".into(), Event::Win => "win".into(), Event::Bounce | Event::Crack | Event::Squelch | Event::Boing | Event::Click | Event::Boost | Event::Thrill(_) => unreachable!("Classic has none of these"),
        }).collect();
        assert_eq!(ev, run.events, "run {n}");
    }
    println!("worst difference {worst:e}");
}
