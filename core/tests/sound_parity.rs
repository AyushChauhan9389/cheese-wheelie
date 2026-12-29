//! Synthesised sounds must match the web game's (ref/sound.*, written by tools/sound-dump.mjs).
use cheese_core::sound::Bank; use std::collections::HashMap;
#[test]
fn matches_the_web_game() {
    let idx: HashMap<String, Vec<[usize; 2]>> = serde_json::from_slice(&std::fs::read("../ref/sound.json").expect("run tools/sound-dump.mjs first")).unwrap(); let bin = std::fs::read("../ref/sound.bin").unwrap(); let b = Bank::synthesise();
    let one = |v: &Vec<f32>| vec![v.clone()]; let mut n = 0;
    for (name, got) in [("gap", b.gap.clone()), ("rivet", b.rivet.clone()), ("squeak", b.squeak.clone()), ("claws", b.claws.clone()), ("creak", b.creak.clone()), ("landWood", one(&b.land_wood)), ("landMetal", one(&b.land_metal)), ("hopWood", one(&b.hop_wood)), ("hopMetal", one(&b.hop_metal)), ("bird", one(&b.bird)), ("whoosh", one(&b.whoosh)), ("fall", one(&b.fall)), ("checkpoint", one(&b.checkpoint)), ("win", one(&b.win)), ("click", one(&b.click)), ("crashWood", one(&b.crash_wood)), ("crashMetal", one(&b.crash_metal)), ("excWood", one(&b.roll_wood)), ("excMetal", one(&b.roll_metal)), ("irWood", one(&b.ir_wood)), ("irMetal", one(&b.ir_metal)), ("wind", b.wind.to_vec()), ("air", b.air.to_vec())] {
        let want = &idx[name]; assert_eq!(got.len(), want.len(), "{name}"); n += 1;
        for (i, (g, [o, len])) in got.iter().zip(want).enumerate() { assert_eq!(g.len(), *len, "{name}[{i}] length");
            let worst = g.iter().zip(bin[o * 4..(o + len) * 4].chunks_exact(4)).map(|(g, w)| (g - f32::from_le_bytes(w.try_into().unwrap())).abs()).fold(0.0, f32::max); println!("{name}[{i}]: {worst:e}"); assert!(worst < 1e-4, "{name}[{i}] differs by {worst}") }
    }
    assert_eq!(n, idx.len(), "every sound is compared");
}
