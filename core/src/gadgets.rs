//! Models of the livelier obstacles and the scenery, each in its own frame. The original course has none of these.
use crate::{decks::Skin, geo::*, level::*}; use glam::{DMat4, DVec3}; use std::f64::consts::{PI, TAU};
type Mesh = (Skin, Geo);
const STEEL: [f64; 3] = [0.86, 0.845, 0.82]; const DARK: [f64; 3] = [0.42, 0.42, 0.42]; const RED: [f64; 3] = [0.80, 0.10, 0.06]; const WHITE: [f64; 3] = [0.80, 0.785, 0.74]; const YELLOW: [f64; 3] = [0.98, 0.62, 0.07];
/// Marks new paint for the shader.
const FRESH: [f64; 2] = [0.0, 2.0];
fn done(g: Vec<Mesh>) -> Vec<Mesh> { g.into_iter().map(|(k, mut g)| { g.fix_winding(); (k, g) }).collect() }
fn at(x: f64, y: f64, z: f64) -> DMat4 { DMat4::from_translation(DVec3::new(x, y, z)) }
fn rod(g: &mut Geo, a: [f64; 3], b: [f64; 3], r: f64, sides: usize) { g.tube(&[DVec3::from(a), DVec3::from(b)], r, Tube { sides, u_len: 1.0, closed: false, up: None }) }
/// A solid of revolution in flat facets, so that edges stay crisp.
fn turned(g: &mut Geo, prof: &[[f64; 2]], seg: usize) { for p in prof.windows(2) { g.lathe(0.0, 0.0, p, Lathe { seg, us: Some(0.3), ..Default::default() }) } }

/// Standing on the ground at the origin.
pub fn barrel() -> Vec<Mesh> {
    let (mut w, mut s, mut p) = (Geo::new(), Geo::new(), Geo::new()); let mut r = Rng::new(4242); let h = BARREL_H; let wide = |y: f64| 0.285 + 0.075 * (PI * (y / h)).sin().powf(0.8);
    const STAVES: usize = 16;
    for k in 0..STAVES { let b = 0.62 + r.next() * 0.3; w.tint = [b * 0.92, b * 0.66, b * 0.46]; let (row, u0) = ((r.next() * 4.99).floor(), r.next()); let mut prev: Option<Vec<u32>> = None;
        for j in 0..=8 { let y = h * j as f64 / 8.0; let now: Vec<u32> = [(0.02, -0.012, -0.5), (0.12, 0.0, -0.2), (0.88, 0.0, 0.2), (0.98, -0.012, 0.5)].iter().map(|&(f, dr, lean)| { let a = (k as f64 + f) / STAVES as f64 * TAU; let (sn, c) = a.sin_cos(); let (ln, lc) = (a + lean).sin_cos(); let q = wide(y) + dr; w.v(DVec3::new(c * q, y, sn * q), DVec3::new(lc, 0.0, ln), u0 + y / STRIP_LEN, 1.0 - (row + 0.1 + 0.8 * f) * ROW_H, 0.55 + 0.45 * (y * 3.0).min(1.0), 0.0) }).collect();
            if let Some(q) = prev { for i in 0..3 { w.q(q[i], q[i + 1], now[i + 1], now[i]) } } prev = Some(now) } }
    w.tint = [0.55, 0.40, 0.28]; w.lathe(0.0, 0.0, &[[0.26, h - 0.05], [0.001, h - 0.05]], Lathe { seg: 24, us: Some(0.07), ..Default::default() }); w.lathe(0.0, 0.0, &[[0.285, h], [0.255, h], [0.255, h - 0.05]], Lathe { seg: 32, us: Some(0.07), ..Default::default() });
    for y in [0.08, 0.27, 0.62, 0.81] { s.tint = [0.55, 0.55, 0.56]; let (a, b) = (wide(y) + 0.008, wide(y + 0.055) + 0.008); turned(&mut s, &[[a - 0.01, y], [a, y], [b, y + 0.055], [b - 0.01, y + 0.055]], 40) }
    p.tint = RED; p.lathe(0.0, 0.0, &[[wide(0.36) + 0.004, 0.36], [wide(0.475) + 0.005, 0.475], [wide(0.59) + 0.004, 0.59]], Lathe { seg: 40, us: Some(0.07), ..Default::default() }); done(vec![(Skin::Wood, w), (Skin::Steel, s), (Skin::Paint, p)])
}
/// The turning part: the post stands at the origin and the beam points along +X.
pub fn sweeper(length: f64) -> Vec<Mesh> {
    let (mut p, mut s) = (Geo::new(), Geo::new()); s.tint = STEEL; turned(&mut s, &[[0.001, -0.62], [0.42, -0.62], [0.42, -0.54], [0.16, -0.50], [0.12, -0.46], [0.12, 0.10], [0.19, 0.13], [0.19, 0.47], [0.12, 0.53], [0.001, 0.55]], 28);
    p.aux = [0.0, 1.0]; let n = (length / 0.5).round() as usize; let l = (length - 0.15) / n as f64;
    for i in 0..n { p.tint = if i % 2 == 0 { RED } else { WHITE }; let a = 0.15 + l * i as f64; rod(&mut p, [a, SWEEP_H, 0.0], [a + l, SWEEP_H, 0.0], SWEEP_R, 16) }
    s.dome(length, SWEEP_H, 0.0, SWEEP_R + 0.012, 0.06, Ax::X, 14); for i in 0..=n { let x = 0.15 + l * i as f64; rod(&mut s, [x - 0.012, SWEEP_H, 0.0], [x + 0.012, SWEEP_H, 0.0], SWEEP_R + 0.006, 16) } done(vec![(Skin::Paint, p), (Skin::Steel, s)])
}
pub const FAN_Y: f64 = 1.15; const FAN_R: f64 = 1.05;
/// Blows along -Z; the bracket reaches forward to the deck. Then the blades alone, turning about Z.
pub fn fan() -> [Vec<Mesh>; 2] {
    let (mut p, mut s) = (Geo::new(), Geo::new()); p.aux = [0.0, 1.0]; p.tint = YELLOW; let ring = |r: f64, z: f64| (0..=48).map(|i| { let (sn, c) = (i as f64 / 48.0 * TAU).sin_cos(); DVec3::new(c * r, FAN_Y + sn * r, z) }).collect::<Vec<_>>(); let loop_ = |sides, u_len| Tube { sides, u_len, closed: true, up: Some(DVec3::Z) };
    for z in [-0.17, 0.17] { p.tube(&ring(FAN_R + 0.06, z), 0.05, loop_(10, 1.0)) } s.tint = STEEL; for z in [-0.17, 0.17] { for r in [0.32, 0.62, 0.88] { s.tube(&ring(r, z), 0.012, loop_(6, 1.0)) } for k in 0..8 { let (sn, c) = (k as f64 / 8.0 * TAU).sin_cos(); rod(&mut s, [c * 0.12, FAN_Y + sn * 0.12, z], [c * (FAN_R + 0.04), FAN_Y + sn * (FAN_R + 0.04), z], 0.014, 6) } }
    for k in 0..12 { let (sn, c) = ((k as f64 + 0.5) / 12.0 * TAU).sin_cos(); let q = FAN_R + 0.06; rod(&mut s, [c * q, FAN_Y + sn * q, -0.17], [c * q, FAN_Y + sn * q, 0.17], 0.02, 6) }
    s.tint = DARK; for x in [-0.55, 0.55] { rod(&mut s, [x, -0.32, 0.0], [x, FAN_Y - 0.92, 0.0], 0.06, 10) } s.m = at(0.0, -0.25, 0.3); s.plate(1.5, 2.0, 0.12, Plate { us: 0.3, bottom: true, ..Default::default() }); s.m = DMat4::IDENTITY; rod(&mut s, [0.0, FAN_Y, 0.10], [0.0, FAN_Y, 0.34], 0.17, 18); s.dome(0.0, FAN_Y, 0.34, 0.17, 0.07, Ax::Z, 18);
    let (mut b, mut hub) = (Geo::new(), Geo::new()); b.aux = [0.0, 1.0]; for k in 0..5 { b.tint = if k == 0 { RED } else { WHITE }; b.m = DMat4::from_rotation_z(k as f64 / 5.0 * TAU) * at(0.0, 0.52, 0.0) * DMat4::from_rotation_y(0.55) * DMat4::from_rotation_x(PI / 2.0) * at(0.0, 0.01, 0.40); b.plate(0.36, 0.80, 0.02, Plate { bottom: true, nx: 1, nz: Some(2), ..Default::default() }) }
    hub.tint = STEEL; rod(&mut hub, [0.0, 0.0, -0.08], [0.0, 0.0, 0.08], 0.13, 16); hub.dome(0.0, 0.0, -0.08, 0.13, 0.08, Ax::NegZ, 16); [done(vec![(Skin::Paint, p), (Skin::Steel, s)]), done(vec![(Skin::Paint, b), (Skin::Steel, hub)])]
}
/// The moving top of a conveyor. The shader draws and scrolls the slats; red in the tint says which way the arrows point.
pub fn belt(width: f64, length: f64, forward: bool) -> Vec<Mesh> { let mut g = Geo::new(); g.tint = [forward as u8 as f64, 0.0, 0.0]; g.m = at(0.0, 0.0, -0.08); g.plate(width, length - 0.16, 0.03, Plate { us: 0.3, chamfer: 0.01, bottom: true, ..Default::default() }); done(vec![(Skin::Belt, g)]) }
const SILKS: [[[f64; 3]; 2]; 4] = [[[0.82, 0.12, 0.08], [0.92, 0.88, 0.78]], [[0.95, 0.62, 0.08], [0.90, 0.30, 0.06]], [[0.07, 0.38, 0.45], [0.92, 0.88, 0.78]], [[0.24, 0.18, 0.50], [0.95, 0.62, 0.10]]];
pub const SILK_COUNT: usize = SILKS.len();
/// A hot-air balloon; the basket hangs at the origin.
pub fn balloon(silk: usize) -> Vec<Mesh> {
    let (mut c, mut w, mut s) = (Geo::new(), Geo::new(), Geo::new()); const GORES: usize = 16;
    // from the crown (t = 0) down to the mouth (t = 1)
    let shape = |t: f64| { let a = t * PI * 0.88; (2.1 * a.sin().powf(0.95) * (1.0 - 0.18 * t * t), 4.6 + 2.3 * a.cos()) };
    for k in 0..GORES { c.tint = SILKS[silk][k % 2]; let mut prev: Option<Vec<u32>> = None; for j in 0..=22 { let t = 0.004 + 0.996 * j as f64 / 22.0; let ((r, y), (r1, y1), (r0, y0)) = (shape(t), shape((t + 0.01).min(1.0)), shape((t - 0.01).max(0.0))); let (nr, ny) = (y0 - y1, r1 - r0);
        let now: Vec<u32> = (0..=4).map(|i| { let f = i as f64 / 4.0; let a = (k as f64 + f) / GORES as f64 * TAU; let (sn, co) = a.sin_cos(); let puff = 1.0 + 0.035 * (PI * f).sin(); c.v(DVec3::new(co * r * puff, y, sn * r * puff), DVec3::new(co * nr, ny, sn * nr), f, t * 4.0, 0.75 + 0.25 * (PI * f).sin(), 0.0) }).collect(); if let Some(p) = prev { for i in 0..4 { c.q(p[i], p[i + 1], now[i + 1], now[i]) } } prev = Some(now) } }
    w.tint = [0.60, 0.42, 0.26]; w.lathe(0.0, 0.0, &[[0.001, 0.0], [0.40, 0.0], [0.47, 0.60], [0.50, 0.64], [0.42, 0.64], [0.36, 0.05], [0.001, 0.05]], Lathe { seg: 20, us: Some(0.07), ..Default::default() }); s.tint = [0.5, 0.42, 0.32]; let (r, y) = shape(1.0); for k in 0..8 { let (sn, co) = (k as f64 / 8.0 * TAU).sin_cos(); rod(&mut s, [co * 0.46, 0.62, sn * 0.46], [co * r, y, sn * r], 0.014, 5) } done(vec![(Skin::Cloth, c), (Skin::Wood, w), (Skin::Rope, s)])
}
/// A platform of its own with a gun carriage; then the gun alone, muzzle at the origin, shooting along -Z.
pub fn cannon() -> [Vec<Mesh>; 2] {
    let (mut w, mut p, mut s, mut g) = (Geo::new(), Geo::new(), Geo::new(), Geo::new()); let mut r = Rng::new(99); p.aux = [0.0; 2];
    for k in 0..5 { let b = 0.8 + r.next() * 0.3; w.tint = [b, b * 0.95, b * 0.86]; w.m = at(-0.92 + 0.46 * k as f64, 0.0, 1.95); w.timber(2.3, 0.44, 0.14, Timber { row: (k % 5) as f64, u0: r.next(), bottom: true, seed: k as f64, ..Default::default() }) }
    w.tint = [0.42, 0.29, 0.20]; for z in [1.6, 0.1] { w.m = at(-1.15, -0.14, z) * DMat4::from_rotation_y(-PI / 2.0); w.timber(2.3, 0.2, 0.32, Timber { row: 1.0, bottom: true, seed: z, ..Default::default() }) }
    p.tint = RED; for (x, l) in [(-1.17, 2.34), (1.17, 2.34)] { p.m = at(x, 0.03, 1.97); p.timber(l, 0.1, 0.2, Timber { row: 2.0, bottom: true, seed: x, ..Default::default() }) }
    w.tint = [0.50, 0.33, 0.22]; for x in [-0.27, 0.27] { w.m = at(x, 0.62, 1.45); w.timber(1.25, 0.12, 0.44, Timber { row: 3.0, bottom: true, seed: x + 5.0, ..Default::default() }) } w.m = DMat4::IDENTITY; p.m = DMat4::IDENTITY;
    for x in [-0.42, 0.42] { for z in [0.45, 1.2] { w.m = at(x, 0.24, z) * DMat4::from_rotation_z(PI / 2.0); w.tint = [0.45, 0.30, 0.20]; w.lathe(0.0, 0.0, &[[0.001, -0.05], [0.24, -0.05], [0.24, 0.05], [0.001, 0.05]], Lathe { seg: 24, us: Some(0.1), ..Default::default() }); s.tint = DARK; s.m = w.m; turned(&mut s, &[[0.235, -0.055], [0.255, -0.055], [0.255, 0.055], [0.235, 0.055]], 24); turned(&mut s, &[[0.001, -0.08], [0.06, -0.08], [0.06, 0.08], [0.001, 0.08]], 14) } }
    g.tint = [0.30, 0.30, 0.32]; g.m = at(0.0, MUZZLE, 0.0) * DMat4::from_rotation_x(PI / 2.0 - 0.10); // the lathe's axis lies along the barrel, a little nose-up
    g.tint = [0.05; 3]; turned(&mut g, &[[0.001, 0.5], [0.26, 0.5], [0.26, 0.0]], 32); g.tint = [0.30, 0.30, 0.32]; turned(&mut g, &[[0.26, 0.0], [0.30, 0.0], [0.33, 0.05], [0.33, 0.12], [0.27, 0.17], [0.28, 0.55], [0.32, 0.58], [0.32, 0.66], [0.29, 0.69], [0.33, 1.15], [0.36, 1.18], [0.36, 1.28], [0.26, 1.40], [0.09, 1.46], [0.09, 1.50], [0.13, 1.56], [0.09, 1.64], [0.001, 1.66]], 36); g.m = DMat4::IDENTITY;
    [done(vec![(Skin::Wood, w), (Skin::Paint, p), (Skin::Steel, s)]), done(vec![(Skin::Steel, g)])]
}
/// A wobbling lump of soft cheese around the origin.
pub fn blob() -> Vec<Mesh> {
    let mut g = Geo::new(); g.tint = [1.0; 3]; let (n, m) = (22usize, 14usize); let rad = |a: f64, b: f64| BLOB_R * (1.0 + 0.10 * (3.0 * a + 1.0).sin() * b.sin() + 0.07 * (5.0 * a).cos() * (2.0 * b).sin() + 0.06 * (3.0 * b).cos());
    let p = |a: f64, b: f64| { let (sa, ca) = a.sin_cos(); let (sb, cb) = b.sin_cos(); DVec3::new(ca * sb, cb, sa * sb) * rad(a, b) }; let mut prev: Option<Vec<u32>> = None;
    for j in 0..=m { let b = (0.02 + 0.96 * j as f64 / m as f64) * PI; let row: Vec<u32> = (0..=n).map(|i| { let a = i as f64 / n as f64 * TAU; let e = 0.01; let q = (p(a, b + e) - p(a, b - e)).cross(p(a + e, b) - p(a - e, b)); let o = p(a, b); let q = if q.dot(o) < 0.0 { -q } else { q }; g.v(o, q, a, b, 1.0, 0.0) }).collect(); if let Some(q) = prev { for i in 0..n { g.q(q[i], q[i + 1], row[i + 1], row[i]) } } prev = Some(row) } done(vec![(Skin::Goo, g)])
}
/// A flat splat with a rounded rim, `r` across from the middle to its edge on average.
pub fn puddle(r: f64) -> Vec<Mesh> {
    let mut g = Geo::new(); g.tint = [1.0; 3]; let edge = |a: f64| r * (0.92 + 0.13 * (3.0 * a + 0.6).sin() + 0.09 * (7.0 * a).sin() + 0.05 * (11.0 * a + 2.0).cos()); let n = 72; let rows = [(0.0, 0.034, 0.0), (0.45, 0.032, 0.0), (0.80, 0.030, 0.15), (0.93, 0.022, 0.6), (1.0, 0.003, 1.2)]; let mut prev: Option<Vec<u32>> = None;
    for (k, y, out) in rows { let row: Vec<u32> = (0..=n).map(|i| { let a = i as f64 / n as f64 * TAU; let (s, c) = a.sin_cos(); let q = edge(a) * k; g.v(DVec3::new(c * q, y, s * q), DVec3::new(c * out, 1.0, s * out), c * q, s * q, 1.0, 0.0) }).collect(); if let Some(q) = prev { for i in 0..n { g.q(q[i], q[i + 1], row[i + 1], row[i]) } } prev = Some(row) } done(vec![(Skin::Goo, g)])
}
/// The top of a slippery deck, from its near edge along -Z, with icicles or drips over the sides.
pub fn slab(width: f64, length: f64, cheese: bool, bend: Option<(f64, f64)>) -> Vec<Mesh> {
    let mut g = Geo::new(); g.bend = bend; g.tint = [1.0; 3]; let x = width / 2.0; g.prism(&[[x, -0.16, 0.6], [x, 0.0, 1.0], [-x, 0.0, 1.0], [-x, -0.16, 0.6]], length, 16, 0.045, 0.25); /* in short pieces, to follow a bend */ let mut r = Rng::new(if cheese { 21 } else { 12 }); let mut hang = |x: f64, z: f64| { let l = 0.10 + 0.42 * r.next().powi(2); let q = 0.035 + 0.045 * r.next(); let tip = if cheese { [[q * 0.75, -l * 0.8], [q * 1.05, -l * 0.94], [q * 0.7, -l - q * 0.8], [0.002, -l - q * 1.2]] } else { [[q * 0.66, -l * 0.35], [q * 0.4, -l * 0.65], [q * 0.18, -l * 0.9], [0.002, -l]] }; let mut prof = vec![[q * 1.3, 0.0]]; prof.extend(tip); prof.reverse(); g.m = at(0.0, -0.10, 0.0); g.lathe(x, z, &prof, Lathe { seg: 10, us: Some(1.0), ..Default::default() }) };
    for q in [-1.0, 1.0] { let mut z = 0.15; while z < length - 0.1 { hang(q * (width / 2.0 - 0.01), -z); z += 0.17 } } for z in [0.0, -length] { let mut x = -width / 2.0 + 0.15; while x < width / 2.0 - 0.1 { hang(x, z); x += 0.19 } } done(vec![(if cheese { Skin::Goo } else { Skin::Ice }, g)])
}
/// A curling stone of polished granite with a red handle, standing at the origin.
pub fn stone() -> Vec<Mesh> {
    let (mut g, mut s, mut p) = (Geo::new(), Geo::new(), Geo::new()); let (r, h) = (STONE_R, STONE_H * 0.74); g.aux = [0.0, 3.0]; p.aux = FRESH;
    g.tint = [0.10, 0.105, 0.125]; g.lathe(0.0, 0.0, &[[0.001, 0.012], [r * 0.62, 0.0], [r * 0.84, 0.03], [r * 0.97, h * 0.30], [r, h * 0.42]], Lathe { seg: 40, us: Some(0.55), ..Default::default() }); g.tint = [0.42, 0.44, 0.47]; g.lathe(0.0, 0.0, &[[r, h * 0.42], [r * 1.004, h * 0.50], [r, h * 0.58]], Lathe { seg: 40, us: Some(0.55), ..Default::default() }); g.tint = [0.10, 0.105, 0.125]; g.lathe(0.0, 0.0, &[[r, h * 0.58], [r * 0.97, h * 0.72], [r * 0.84, h * 0.94], [r * 0.60, h], [0.001, h]], Lathe { seg: 40, us: Some(0.55), ..Default::default() });
    s.tint = STEEL; turned(&mut s, &[[0.075, h], [0.075, h + 0.018], [0.03, h + 0.024], [0.03, h + 0.075]], 20); p.tint = RED; let y = h + 0.082; p.tube(&[DVec3::new(0.0, y - 0.012, 0.02), DVec3::new(0.0, y + 0.006, -0.03), DVec3::new(0.0, y + 0.012, -0.11), DVec3::new(0.0, y + 0.010, -0.20)], 0.028, Tube { sides: 12, u_len: 1.0, closed: false, up: Some(DVec3::Y) }); p.dome(0.0, y + 0.010, -0.20, 0.028, 0.026, Ax::NegZ, 12); p.dome(0.0, y - 0.012, 0.02, 0.028, 0.026, Ax::Z, 12);
    done(vec![(Skin::Paint, g), (Skin::Steel, s), (Skin::Paint, p)])
}
/// A flipping block, the same from above and below. The origin is the middle of its near edge on top.
pub fn block(width: f64, length: f64, thick: f64) -> Vec<Mesh> {
    let (mut p, mut s) = (Geo::new(), Geo::new()); p.aux = [0.0, 1.0]; let n = 6; let l = length / n as f64;
    for (y, turn) in [(0.0, 0.0), (-thick, PI)] { for k in 0..n { p.tint = if k % 2 == 0 { YELLOW } else { [0.10, 0.10, 0.11] }; p.m = at(0.0, y, -length / 2.0) * DMat4::from_rotation_z(turn) * at(0.0, 0.0, length / 2.0 - l * k as f64); p.plate(width - 0.02, l, thick / 2.0 - 0.005, Plate { chamfer: 0.008, nx: 2, nz: Some(1), ..Default::default() }) } }
    s.tint = STEEL; for z in [0.06, -length - 0.06] { rod(&mut s, [0.0, -thick / 2.0, z], [0.0, -thick / 2.0, z * 0.5 - length * 0.25], 0.07, 14) } for x in [-1.0, 1.0] { s.m = at(x * (width / 2.0), 0.0, 0.0); s.plate(0.03, length, thick, Plate { bottom: true, us: 0.3, chamfer: 0.006, nx: 1, ..Default::default() }) } done(vec![(Skin::Paint, p), (Skin::Steel, s)])
}
/// A springy post in yellow and white with a red cap.
pub fn bumper() -> Vec<Mesh> {
    let (mut p, mut s, mut cap) = (Geo::new(), Geo::new(), Geo::new()); let (r, h) = (BUMPER_R, BUMPER_H); p.aux = FRESH; cap.aux = FRESH; s.tint = STEEL; turned(&mut s, &[[r * 1.12, 0.0], [r * 1.12, 0.05], [r * 0.80, 0.08], [r * 0.80, h * 0.80], [r * 0.62, h * 0.82]], 32);
    const PADS: usize = 6; for k in 0..PADS { for j in 0..6 { p.tint = if (k + j) % 2 == 0 { YELLOW } else { WHITE }; let (y0, y1) = (0.10 + (h * 0.72 - 0.10) * j as f64 / 6.0, 0.10 + (h * 0.72 - 0.10) * (j + 1) as f64 / 6.0); let bulge = |y: f64| r * (0.90 + 0.14 * (PI * (y - 0.10) / (h * 0.72 - 0.10)).sin());
        let mut prev: Option<Vec<u32>> = None; for i in 0..=6 { let f = i as f64 / 6.0; let a = (k as f64 + 0.05 + 0.90 * f) / PADS as f64 * TAU; let (sn, c) = a.sin_cos(); let puff = 1.0 + 0.05 * (PI * f).sin(); let (la, lc) = (a + (f - 0.5) * 0.7).sin_cos(); let row: Vec<u32> = [y0, y1].iter().map(|&y| { let q = bulge(y) * puff; p.v(DVec3::new(c * q, y, sn * q), DVec3::new(lc, 0.0, la), f * 0.1 + k as f64 * 0.3, y * 0.4, 0.7 + 0.3 * (PI * f).sin(), 0.0) }).collect(); if let Some(q) = prev { p.q(q[0], q[1], row[1], row[0]) } prev = Some(row) } } }
    cap.tint = RED; cap.lathe(0.0, 0.0, &[[r * 0.86, h * 0.78], [r * 0.92, h * 0.84], [r * 0.86, h * 0.92], [r * 0.62, h * 1.00], [r * 0.30, h * 1.05], [0.002, h * 1.06]], Lathe { seg: 32, us: Some(0.07), ..Default::default() }); let mut out = done(vec![(Skin::Paint, p), (Skin::Steel, s)]); out.extend(done(vec![(Skin::Paint, cap)])); out
}
/// A painted box around the origin at ground level, lying along Z. Walls get a round padded top.
pub fn block_of(along: f64, across: f64, h: f64, wall: bool, paint: [f64; 3]) -> Vec<Mesh> {
    let mut p = Geo::new(); p.aux = FRESH; if wall {
        p.tint = paint; let r = across; let mut poly = vec![[r, -0.35, 0.6], [r, h - r, 1.0]]; for k in 1..6 { let (s, c) = (k as f64 / 6.0 * PI).sin_cos(); poly.push([c * r, h - r + s * r, 1.0]) } poly.extend([[-r, h - r, 1.0], [-r, -0.35, 0.6]]); p.m = at(0.0, 0.0, along); p.prism(&poly, along * 2.0, (along * 2.0 / 0.8).ceil() as usize, 0.01, 0.12);
    } else { // a cheese crate: planks of paint with a pale band
        let bands = 3; for k in 0..bands { p.tint = if k == 1 { WHITE } else { paint }; let y = h - h * k as f64 / bands as f64; p.m = at(0.0, y, along); p.plate(across * 2.0 + if k == 1 { 0.02 } else { 0.0 }, along * 2.0, h / bands as f64 + if k + 1 == bands { 0.12 } else { 0.0 }, Plate { chamfer: 0.035, nx: 2, nz: Some(2), us: 0.12, ..Default::default() }) }
    } done(vec![(Skin::Paint, p)])
}
/// A ball of cheese in red wax with a yellow stripe, so that its rolling shows.
pub fn ball() -> Vec<Mesh> {
    let mut g = Geo::new(); g.aux = FRESH; let (n, m) = (32usize, 18usize); for k in 0..n { g.tint = if k % 8 < 2 { YELLOW } else { RED }; let mut prev: Option<[u32; 2]> = None; for j in 0..=m { let b = (0.004 + 0.992 * j as f64 / m as f64) * PI; let row = [k, k + 1].map(|i| { let a = i as f64 / n as f64 * TAU; let d = DVec3::new(b.cos(), b.sin() * a.cos(), b.sin() * a.sin()); g.v(d * BALL_R, d, a * 0.12, b * 0.12, 1.0, 0.0) }); if let Some(q) = prev { g.q(q[0], q[1], row[1], row[0]) } prev = Some(row) } } done(vec![(Skin::Paint, g)])
}
/// Two cheeks and an axle that a big gun rests on; they turn with it.
pub fn cradle(height: f64) -> Vec<Mesh> {
    let mut s = Geo::new(); s.tint = DARK; for x in [-0.72, 0.72] { s.m = at(x, height + 0.28, 1.95); s.plate(0.14, 0.95, 1.24, Plate { chamfer: 0.03, bottom: true, nx: 1, nz: Some(1), us: 0.3, ..Default::default() }) } s.m = DMat4::IDENTITY; rod(&mut s, [-0.86, height + 0.02, 1.48], [0.86, height + 0.02, 1.48], 0.13, 16); done(vec![(Skin::Steel, s)])
}
/// What a big gun stands on, with its muzzle's ground point at the origin: a pedestal beside the course, or an arch `width` wide over it.
pub fn stand(height: f64, width: Option<f64>, paint: [f64; 3]) -> Vec<Mesh> {
    let (mut p, mut s) = (Geo::new(), Geo::new()); p.tint = paint; p.aux = FRESH; let y = height - 0.95;
    match width {
        None => { p.lathe(0.0, 1.5, &[[1.15, -1.6], [1.15, y - 0.12], [1.05, y], [0.002, y]], Lathe { seg: 40, us: Some(0.07), ..Default::default() }); s.tint = STEEL; s.lathe(0.0, 1.5, &[[1.17, y - 0.42], [1.19, y - 0.40], [1.19, y - 0.32], [1.17, y - 0.30]], Lathe { seg: 40, us: Some(0.3), ..Default::default() }) }
        Some(w) => { for x in [-1.0, 1.0] { p.m = at(x * w / 2.0, y, 1.8); p.plate(0.4, 0.6, y + 0.6, Plate { chamfer: 0.04, bottom: true, nx: 1, nz: Some(1), us: 0.12, ..Default::default() }) } p.m = at(0.0, y + 0.02, 2.3); p.plate(w + 0.8, 1.6, 0.30, Plate { chamfer: 0.05, bottom: true, nx: 4, nz: Some(2), us: 0.12, ..Default::default() }) }
    } done(vec![(Skin::Paint, p), (Skin::Steel, s)])
}
/// A mousetrap lying flat: the board with its spring and bait, then the bar, lying back towards +Z from the hinge at the origin. The hinge is on the board's middle.
pub const TRAP_HINGE: f64 = 0.075;
pub fn mousetrap() -> [Vec<Mesh>; 2] {
    let (mut w, mut s, mut p, mut bar) = (Geo::new(), Geo::new(), Geo::new(), Geo::new()); let (l, x) = (TRAP_ALONG, TRAP_ACROSS); w.tint = [1.05, 0.90, 0.70];
    for k in 0..3 { w.m = at(-x + x * 2.0 / 3.0 * (k as f64 + 0.5), 0.045, l); w.timber(l * 2.0, x * 2.0 / 3.0 - 0.006, 0.06, Timber { row: k as f64, u0: 0.3 * k as f64, seed: k as f64 + 3.0, ..Default::default() }) }
    s.tint = STEEL; for q in [-1.0, 1.0] { for k in 0..7 { let a = q * (0.14 + 0.032 * k as f64); s.m = at(a, TRAP_HINGE, 0.0) * DMat4::from_rotation_z(PI / 2.0); turned(&mut s, &[[0.030, -0.011], [0.050, -0.011], [0.050, 0.011], [0.030, 0.011]], 16) } } s.m = DMat4::IDENTITY; rod(&mut s, [-x + 0.04, TRAP_HINGE, 0.0], [x - 0.04, TRAP_HINGE, 0.0], 0.016, 8);
    s.tint = [0.90, 0.72, 0.36]; s.m = at(0.0, 0.075, -0.16); s.plate(0.34, 0.26, 0.012, Plate { bottom: true, us: 0.3, chamfer: 0.004, ..Default::default() }); s.m = DMat4::IDENTITY; p.aux = FRESH; p.tint = YELLOW; p.m = at(0.0, 0.15, -0.22); p.plate(0.18, 0.15, 0.075, Plate { chamfer: 0.012, bottom: true, us: 0.1, ..Default::default() });
    p.tint = RED; p.m = at(0.0, 0.049, -l + 0.14); p.plate(x * 2.0 - 0.02, 0.10, 0.01, Plate { us: 0.1, ..Default::default() });
    bar.tint = [0.95, 0.93, 0.90]; let (e, far) = (x - 0.07, l - 0.07); for (a, b) in [([-e, 0.0, 0.0], [-e, 0.0, far]), ([-e, 0.0, far], [e, 0.0, far]), ([e, 0.0, far], [e, 0.0, 0.0])] { rod(&mut bar, a, b, 0.026, 10) } for q in [-e, e] { bar.dome(q, 0.0, far, 0.027, 0.027, Ax::Z, 10) }
    [done(vec![(Skin::Wood, w), (Skin::Steel, s), (Skin::Paint, p)]), done(vec![(Skin::Steel, bar)])]
}
/// The weight of a press, its underside at the origin, and the frame it runs in, standing on the deck. `along` and `across` are half sizes.
pub fn press(along: f64, across: f64, paint: [f64; 3]) -> [Vec<Mesh>; 2] {
    let (mut p, mut s, mut f, mut b) = (Geo::new(), Geo::new(), Geo::new(), Geo::new()); let h = 1.05; p.aux = FRESH; p.tint = paint; p.m = at(0.0, h, along); p.plate(across * 2.0, along * 2.0, h - 0.30, Plate { chamfer: 0.05, nx: 3, nz: Some(2), us: 0.12, ..Default::default() });
    let n = 10; for k in 0..n { p.tint = if k % 2 == 0 { YELLOW } else { [0.10, 0.10, 0.11] }; let w = across * 2.04 / n as f64; p.m = at(-across * 1.02 + w * (k as f64 + 0.5), 0.30, along * 1.03); p.plate(w, along * 2.06, 0.22, Plate { chamfer: 0.004, nx: 1, nz: Some(1), us: 0.12, ..Default::default() }) }
    s.tint = DARK; s.m = at(0.0, 0.09, along * 0.96); s.plate(across * 1.94, along * 1.92, 0.09, Plate { chamfer: 0.02, bottom: true, us: 0.3, ..Default::default() }); s.m = DMat4::IDENTITY; s.tint = STEEL; for x in [-across * 0.45, across * 0.45] { rod(&mut s, [x, h - 0.05, 0.0], [x, h + PRESS_UP + 0.9, 0.0], 0.13, 18); s.dome(x, h + PRESS_UP + 0.9, 0.0, 0.13, 0.05, Ax::Y, 18) }
    let (e, top) = (across + 0.45, PRESS_UP + 1.9); f.aux = FRESH; f.tint = paint; for x in [-e, e] { f.m = at(x, top, 0.16); f.plate(0.32, 0.32, top + 0.5, Plate { chamfer: 0.03, bottom: true, nx: 1, nz: Some(1), us: 0.12, ..Default::default() }) } f.m = at(0.0, top, 0.34); f.plate(e * 2.0 + 0.5, 0.68, 0.45, Plate { chamfer: 0.05, bottom: true, nx: 4, nz: Some(1), us: 0.12, ..Default::default() });
    b.tint = DARK; for x in [-across * 0.45, across * 0.45] { b.m = at(x, top, 0.0); turned(&mut b, &[[0.15, -0.50], [0.24, -0.50], [0.24, 0.06], [0.15, 0.06]], 20) } [done(vec![(Skin::Paint, p), (Skin::Steel, s)]), done(vec![(Skin::Paint, f), (Skin::Steel, b)])]
}
/// A cat's paw with its pads at the origin, toes towards -X, and an arm that goes over the edge on the +X side and down into the clouds.
pub fn paw(along: f64, across: f64) -> Vec<Mesh> {
    const FUR: [f64; 3] = [0.92, 0.42, 0.07]; const STRIPE: [f64; 3] = [0.50, 0.17, 0.03]; const SOCK: [f64; 3] = [0.92, 0.88, 0.80]; let mut g = Geo::new(); g.aux = FRESH; let mut egg = |c: [f64; 3], r: [f64; 3], tint: [f64; 3]| { g.tint = tint; let (n, m) = (24usize, 14usize); let mut prev: Option<Vec<u32>> = None; // flattened below
        for j in 0..=m { let b = (0.01 + 0.98 * j as f64 / m as f64) * PI; let row: Vec<u32> = (0..=n).map(|i| { let a = i as f64 / n as f64 * TAU; let d = DVec3::new(b.sin() * a.cos(), b.cos(), b.sin() * a.sin()); g.v(DVec3::new(c[0] + d.x * r[0], (c[1] + d.y * r[1]).max(0.0), c[2] + d.z * r[2]), DVec3::new(d.x / r[0], d.y / r[1], d.z / r[2]), a * 0.12, b * 0.12, 1.0, 0.0) }).collect(); if let Some(q) = prev { for i in 0..n { g.q(q[i], q[i + 1], row[i + 1], row[i]) } } prev = Some(row) } };
    egg([across * 0.15, 0.42, 0.0], [across * 0.95, 0.46, along * 0.92], FUR); for k in 0..4 { let z = (k as f64 - 1.5) * along * 0.52; let x = -across * if k == 0 || k == 3 { 0.62 } else { 0.78 }; egg([x, 0.24, z], [across * 0.34 + 0.06, 0.26, along * 0.205], SOCK) }
    // the arm, in rings of fur and stripes
    let path = |t: f64| { let a = (t * 1.6).min(1.0) * PI / 2.0; let r = 1.5; let x0 = across * 0.3; if t < 0.625 { DVec3::new(x0 + r * 1.25 * a.sin(), 0.62 + r * 0.55 * (a * 2.0).sin() * 0.8 - (1.0 - a.cos()) * 0.9, 0.0) } else { DVec3::new(x0 + r * 1.25, -0.28 - (t - 0.625) * 30.0, 0.0) } };
    let rings = 40; for k in 0..rings { let (a, b) = (k as f64 / rings as f64, (k + 1) as f64 / rings as f64); g.tint = if k % 5 < 2 { STRIPE } else { FUR }; let wide = along * (0.70 + 0.28 * a); g.tube(&[path((a - 0.012).max(0.0)), path((a + b) / 2.0), path(b + 0.012)], wide + 0.004 * (k % 2) as f64, Tube { sides: 20, u_len: 1.0, closed: false, up: Some(DVec3::Z) }) }
    let (mut c, mut out) = (Geo::new(), vec![]); c.tint = [0.93, 0.90, 0.84]; for k in 0..4 { let z = (k as f64 - 1.5) * along * 0.50; let x = -across * if k == 0 || k == 3 { 0.86 } else { 0.98 } - 0.05; rod(&mut c, [x, 0.16, z], [x - 0.13, 0.07, z], 0.030, 8); c.dome(x - 0.13, 0.07, z, 0.030, 0.09, Ax::NegX, 8) } out.extend(done(vec![(Skin::Paint, g), (Skin::Steel, c)])); out
}
/// Half of a sliding fence, from its edge at the origin along -X.
pub fn fence(length: f64, paint: [f64; 3]) -> Vec<Mesh> {
    let (mut p, mut s) = (Geo::new(), Geo::new()); p.aux = FRESH; let (h, t) = (FENCE_H, FENCE_THICK); let n = (length / 0.34).round().max(1.0) as usize; let w = length / n as f64;
    for k in 0..n { p.tint = if k == 0 { RED } else if k % 2 == 0 { paint } else { WHITE }; let x = -w * (k as f64 + 0.5); let y = h - if k % 2 == 0 { 0.0 } else { 0.10 }; p.m = at(x, y, t * 0.6); p.plate(w - 0.025, t * 1.2, y - 0.05, Plate { chamfer: 0.03, bottom: true, nx: 1, nz: Some(1), us: 0.12, ..Default::default() }) }
    s.tint = STEEL; for y in [0.30, h - 0.38] { for z in [-t * 0.8, t * 0.8] { rod(&mut s, [-0.02, y, z], [-length, y, z], 0.035, 8) } } done(vec![(Skin::Paint, p), (Skin::Steel, s)])
}
/// What a lift stands on: the outer tube, which stays, and the rod, which moves with the deck. The origin is the middle of the deck on top.
pub fn piston(paint: [f64; 3], thick: f64) -> [Vec<Mesh>; 2] {
    let (mut p, mut s) = (Geo::new(), Geo::new()); p.aux = FRESH; for (k, y) in [-1.0, -3.0, -5.0, -7.0].into_iter().enumerate() { p.tint = if k % 2 == 0 { paint } else { WHITE }; p.lathe(0.0, 0.0, &[[0.50, y - 2.0], [0.50, y - 0.06], [0.44, y], [0.27, y]], Lathe { seg: 32, us: Some(0.07), ..Default::default() }) }
    s.tint = STEEL; turned(&mut s, &[[0.26, -3.5], [0.26, -thick - 0.18], [0.70, -thick - 0.10], [0.70, -thick]], 28); [done(vec![(Skin::Paint, p)]), done(vec![(Skin::Steel, s)])]
}
