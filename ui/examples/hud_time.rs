//! How long the riding display takes to redraw: hud_time [width height scale]
use cheese_ui::*; use std::time::Instant;
fn main() {
    let a: Vec<f64> = std::env::args().skip(1).filter_map(|s| s.parse().ok()).collect(); let v = if let [w, h, scale] = a[..] { View { w, h, scale } } else { View { w: 1706.67, h: 1066.67, scale: 1.5 } };
    let f = |n: &str| std::fs::read(format!("../assets/fonts/{n}.ttf")).unwrap(); let ui = Ui::new(f("sansitaone-SansitaOne"), f("signika-500"), f("signika-600")); let b = ui.board(v);
    let time = |what: &str, f: &dyn Fn(f64) -> Sprite| { let mut ms: Vec<f64> = (0..60).map(|i| { let t = Instant::now(); let s = f(i as f64 / 60.0); std::hint::black_box(s.rgba.len()); t.elapsed().as_secs_f64() * 1e3 }).collect(); ms.sort_by(f64::total_cmp); println!("{what:8} {:.2} ms, {:?} pixels", ms[30], f(0.3).px) };
    time("needle", &|k| b.hand(&ui, k * 2.0 - 1.0)); time("boost", &|k| b.boost(&ui, k, true, true)); time("digits", &|k| b.digits(&ui, k * 60.0, (k * 60.0) as u32, false));
}
