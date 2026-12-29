//! Scene states saved by tools/shots.mjs.
use cheese_render::Frame; use glam::{Mat4, Vec3};
fn nums(v: &serde_json::Value) -> Vec<f32> { v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect() }
pub fn load(path: &std::path::Path) -> Frame {
    let s: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap(); let n = |k: &str| s[k].as_f64().unwrap() as f32; let m = |k: &str| Mat4::from_cols_slice(&nums(&s[k])); let v = |k: &str| Vec3::from_slice(&nums(&s[k]));
        Frame { time: n("t"), camera: m("world"), fov: n("fov"), sun: v("sun"), sun_target: v("target"), mouse: m("mouse"), wheel: m("wheel"), bones: s["bones"].as_array().unwrap().iter().map(|b| Mat4::from_cols_slice(&nums(b))).collect(), breath: n("breath"), blink: n("blink"), whisk: n("whisk"), whisk_fwd: n("whiskFwd"), drag: v("drag"), focus: n("focus"), focus_range: n("range"), bokeh: n("bokeh"), ..Default::default() }
}
