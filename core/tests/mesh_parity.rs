//! Generated meshes must match the web game's (../ref/meshes.*, written by tools/meshes.mjs).
use cheese_core::{decks, fur, geo::Geo, level::CLASSIC, model::Model, props}; use std::collections::HashMap;
#[derive(serde::Deserialize)] struct Buf { off: usize, len: usize, r#type: String }
#[derive(serde::Deserialize)] struct Ref { name: String, attrs: HashMap<String, Buf>, index: Option<Buf> }
struct Key { list: Vec<Ref>, bin: Vec<u8> }
impl Key {
    fn load() -> Self { Key { list: serde_json::from_slice(&std::fs::read("../ref/meshes.json").expect("run tools/meshes.mjs first")).unwrap(), bin: std::fs::read("../ref/meshes.bin").unwrap() } }
    fn floats(&self, b: &Buf) -> Vec<f32> { assert_eq!(b.r#type, "Float32Array"); self.bin[b.off..b.off + b.len * 4].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() }
    fn bytes(&self, b: &Buf, size: usize) -> &[u8] { &self.bin[b.off..b.off + b.len * size] }
    fn count(&self, b: &Option<Buf>) -> usize { b.as_ref().map_or(0, |b| b.len) }
}
fn compare(k: &Key, r: &Ref, g: &Geo) {
    let flat = |v: &[glam::DVec3]| v.iter().flat_map(|p| p.as_vec3().to_array()).collect::<Vec<f32>>();
    assert_eq!(g.idx.len(), k.count(&r.index), "{}: index count", r.name);
    for (attr, got) in [("position", flat(&g.pos)), ("normal", flat(&g.nor)), ("uv", g.uv.concat()), ("tint", g.tint_ao.concat()), ("aux", g.wear_paint.concat())] {
        let want = k.floats(&r.attrs[attr]); assert_eq!(got.len(), want.len(), "{} {attr}: length", r.name);
        for (i, (a, b)) in got.iter().zip(&want).enumerate() { assert!((a - b).abs() < 2e-5, "{} {attr}[{i}]: {a} vs {b}", r.name) }
    }
}
#[test]
fn decks_match() {
    let k = Key::load(); let d = decks::build(&CLASSIC); let want: Vec<&Ref> = k.list.iter().filter(|r| r.name.contains(':')).collect();
    assert_eq!(d.chunks.len(), want.len());
    for (c, r) in d.chunks.iter().zip(want) { assert_eq!(format!("{}:{:?}", c.deck, c.skin).to_lowercase(), r.name); compare(&k, r, &c.geo) }
    assert_eq!(d.lanterns.len(), 6);
}

fn near(what: &str, got: &[f32], want: &[f32], tol: f32) {
    assert_eq!(got.len(), want.len(), "{what}: length"); let worst = got.iter().zip(want).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    println!("{what}: worst difference {worst:e}"); assert!(worst <= tol, "{what}: {worst} > {tol}");
}
fn plain(k: &Key, r: &Ref, m: &props::Plain, what: &str, tol: f32) {
    assert_eq!(m.idx.len(), k.count(&r.index), "{what}: index count");
    near(&format!("{what} position"), m.pos.as_flattened(), &k.floats(&r.attrs["position"]), tol); near(&format!("{what} uv"), m.uv.as_flattened(), &k.floats(&r.attrs["uv"]), 2e-5); near(&format!("{what} normal"), m.nor.as_flattened(), &k.floats(&r.attrs["normal"]), tol * 60.0);
}
#[test]
fn props_match() {
    let k = Key::load(); let img = image::open("../assets/props/bark_h.webp").unwrap().to_rgb8(); assert_eq!(img.dimensions(), (256, 256));
    let p = props::build(&img.pixels().map(|p| p[0]).collect::<Vec<_>>());
    // unique geometries of the unnamed prop meshes, in creation order
    let mut want: Vec<&Ref> = k.list.iter().filter(|r| r.name.is_empty() && r.attrs.contains_key("position")).collect(); let start = want.iter().position(|r| r.attrs.contains_key("tint")).unwrap(); want.drain(..start); let mut it = want.into_iter(); let mut next = || it.next().unwrap();
    for t in &props::discs(&CLASSIC) { for (_, g) in t { compare(&k, next(), g) } }
    plain(&k, next(), &p.bark, "bark", 1.5e-3); plain(&k, next(), &p.log_end, "log end", 2e-5);
    for g in [&p.chains, &p.gantry_wood, &p.gantry_steel, &p.gate[0].1, &p.gate[1].1, &p.gate[2].1] { compare(&k, next(), g) }
    let f = next(); plain(&k, f, &p.flags, "flags", 2e-5); near("flap", p.flags.flap.as_flattened(), &k.floats(&f.attrs["flap"]), 2e-5);
}
#[test]
fn fur_matches() {
    let k = Key::load(); let m = Model::parse(&std::fs::read("../assets/mouse/mouse.gltf.json").unwrap()); let skin = fur::Skin::new(&m.primitive(0, 0)); let (v, idx) = fur::grow(&skin, 150000, 5);
    let r = k.list.iter().find(|r| r.name == "mouseFur").unwrap(); assert_eq!(idx.len(), k.count(&r.index)); let n = v.len();
    near("fur position", v.iter().flat_map(|v| v.pos).collect::<Vec<_>>().as_slice(), &k.floats(&r.attrs["position"]), 1e-6);
    // packed values may land on the other side of a rounding step, never further
    let check = |name: &str, got: Vec<i32>, want: Vec<i32>| { assert_eq!(got.len(), want.len()); let bad = got.iter().zip(&want).filter(|(a, b)| a != b).count(); let far = got.iter().zip(&want).map(|(a, b)| (a - b).abs()).max().unwrap(); println!("fur {name}: {bad} of {} differ, by at most {far}", got.len()); assert!(far <= 1 && bad * 1000 < got.len()) };
    let u = |name: &str| k.bytes(&r.attrs[name], 1).iter().map(|&b| b as i32).collect::<Vec<_>>();
    check("normal", v.iter().flat_map(|v| v.normal.map(i32::from)).collect(), k.bytes(&r.attrs["normal"], 1).iter().map(|&b| b as i8 as i32).collect());
    check("tangent", v.iter().flat_map(|v| v.tangent.map(i32::from)).collect(), k.bytes(&r.attrs["tangent"], 2).chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as i32).collect());
    check("aux", v.iter().flat_map(|v| v.aux.map(i32::from)).collect(), u("aux")); check("coat", v.iter().flat_map(|v| v.coat.map(i32::from)).collect(), u("coat")); // three.js widens this one to 32 bits when it uploads it
    assert_eq!(r.attrs["skinIndex"].r#type, "Uint32Array"); check("joints", v.iter().flat_map(|v| v.joints.map(i32::from)).collect(), k.bytes(&r.attrs["skinIndex"], 4).chunks_exact(4).map(|b| i32::from_le_bytes(b.try_into().unwrap())).collect()); check("weights", v.iter().flat_map(|v| v.weights.map(i32::from)).collect(), u("skinWeight")); assert_eq!(n, 1050000);
    let (w, wi) = fur::whiskers(&skin); let r = k.list.iter().find(|r| r.name == "mouseWhiskers").unwrap(); assert_eq!(wi.len(), k.count(&r.index));
    near("whisker position", &w.iter().flat_map(|v| v.pos).collect::<Vec<_>>(), &k.floats(&r.attrs["position"]), 1e-6); near("whisker tangent", &w.iter().flat_map(|v| v.tangent).collect::<Vec<_>>(), &k.floats(&r.attrs["tangent"]), 1e-6); near("whisker aux", &w.iter().flat_map(|v| v.aux).collect::<Vec<_>>(), &k.floats(&r.attrs["aux"]), 1e-6);
}
/// The posts used to be a file made by hand for the original course.
#[test]
fn posts_match() {
    #[derive(serde::Deserialize)] struct Old { pos: [f64; 3], r: f64, h: f64 }
    let old: Vec<Old> = serde_json::from_str(include_str!("data/obstacles.json")).unwrap(); let posts = decks::posts(&CLASSIC.surfaces); assert_eq!(old.len(), posts.len());
    let mut worst = 0f64; for (a, b) in old.iter().zip(&posts) { for (x, y) in a.pos.iter().chain([&a.r, &a.h]).zip(b.pos.iter().chain([&b.r, &b.h])) { worst = worst.max((x - y).abs()) } }
    println!("posts: worst difference {worst:e}"); assert!(worst < 0.006, "{worst}");
}
