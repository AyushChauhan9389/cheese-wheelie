//! Replays a scripted ride recorded from the web game (tools/anim-trace.mjs) through the Rust animator.
use cheese_core::{anim::*, model::Model}; use glam::{DAffine3, DQuat, DVec3};
#[derive(serde::Deserialize)] #[serde(rename_all = "camelCase")]
struct Frame { dt: f64, mode: String, v: f64, lean: f64, lean_rate: f64, steer: f64, vy: f64, panic: f64, look: Option<[f64; 3]>, pos: [f64; 3], quat: [f64; 4], bones: Option<Vec<[f64; 12]>>, life: Option<[f64; 7]> }
#[test]
fn matches_the_web_game() {
    let frames: Vec<Frame> = serde_json::from_slice(&std::fs::read("tests/data/anim.json").unwrap()).unwrap();
    let m = Model::parse(&std::fs::read("../assets/mouse/mouse.gltf.json").unwrap()); let rig = Rig::new(&m); let names = rig.names.clone(); let mut a = Animator::new(rig); let mut worst = 0.0f64;
    for (i, f) in frames.iter().enumerate() {
        let mode = match f.mode.as_str() { "idle" => Mode::Idle, "ride" => Mode::Ride, "air" => Mode::Air, "fall" => Mode::Fall, _ => Mode::Win };
        let at = DAffine3::from_rotation_translation(DQuat::from_array(f.quat), DVec3::from(f.pos));
        a.update(f.dt, &State { mode, on_wheel: mode != Mode::Fall, speed: f.v, lean: f.lean, lean_rate: f.lean_rate, steer: f.steer, vy: f.vy, panic: f.panic, look_at: f.look.map(DVec3::from), ..Default::default() }, at);
        let Some(want) = &f.bones else { continue };
        for (j, (got, want)) in a.bones().iter().zip(want).enumerate() { for (g, w) in got.to_cols_array().iter().zip(want) { worst = worst.max((g - w).abs()); assert!((g - w).abs() < 1e-5, "frame {i} ({}) bone {}: {:?} vs {want:?}", f.mode, names[j], got.to_cols_array()) } }
        let l = a.life; for (g, w) in [l.breath, l.drag.x, l.drag.y, l.drag.z, l.blink, l.whisk, l.whisk_fwd].iter().zip(f.life.unwrap()) { assert!((g - w).abs() < 1e-6, "frame {i} life: {l:?} vs {:?}", f.life) }
    }
    println!("worst difference {worst:e}");
}
