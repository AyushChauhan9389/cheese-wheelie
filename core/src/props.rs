//! Turning discs, swinging logs with their gantries, and the finish gate. Ported from js/props.js.
use crate::{geo::*, level::*}; use glam::{DMat4, DVec3}; use std::f64::consts::{FRAC_PI_2, PI};
const TAU: f64 = 6.2832; // the original's rounded value
const SEG: usize = 128; const T: f64 = TURNTABLE_THICK; const R6: f64 = 1.0 / 6.0;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin { Wood, Steel, Chequer, Satin, Rope }
/// A mesh without the painted-timber attributes.
#[derive(Default)]
pub struct Plain { pub pos: Vec<[f32; 3]>, pub nor: Vec<[f32; 3]>, pub uv: Vec<[f32; 2]>, pub flap: Vec<[f32; 2]>, pub idx: Vec<u32> }
pub struct Props { pub bark: Plain, pub log_end: Plain, /// relative to the pivot; swings with the log
    pub chains: Geo, pub gantry_wood: Geo, pub gantry_steel: Geo, pub gate: [(Skin, Geo); 3], pub flags: Plain }

const NO_PLATE: Plate<'static> = Plate { chamfer: 0.008, us: R6, uo: [0.0; 2], nx: 1, nz: Some(1), bottom: true, sides: true, wear: None };
fn shift(x: f64, y: f64, z: f64) -> DMat4 { DMat4::from_translation(DVec3::new(x, y, z)) }
fn paint(g: &mut Geo, wear: f64) { g.aux = [wear, 1.0] }
fn bare(g: &mut Geo) { g.aux = [0.0; 2]; g.tint = [1.0; 3] }
fn vd(g: &mut Geo, p: DVec3, n: DVec3, u: f64, w: f64, ao: f64) -> u32 { let wear = g.aux[0]; g.v(p, n, u, w, ao, wear) }
/// Lathe whose profile is split into flat facets.
fn turned(g: &mut Geo, prof: &[[f64; 2]], seg: usize, ao: Option<&dyn Fn(f64) -> f64>) { for p in prof.windows(2) { g.lathe(0.0, 0.0, p, Lathe { seg, us: Some(R6), ao, ..Default::default() }) } }
/// Flat ring; `planar` maps the texture straight down instead of around.
#[allow(clippy::too_many_arguments)]
fn annulus(g: &mut Geo, r0: f64, r1: f64, y: f64, planar: f64, up: f64, ao: f64, ao0: f64) {
    let ids: Vec<[u32; 2]> = (0..=SEG).map(|i| { let t = i as f64 / SEG as f64 * PI * 2.0; let (s, c) = t.sin_cos(); [(r0, ao0), (r1, ao)].map(|(r, o)| { let (u, v) = if planar != 0.0 { (c * r * planar, s * r * planar) } else { (t * r1 * R6, r * R6) }; vd(g, DVec3::new(c * r, y, s * r), DVec3::Y * up, u, v, o) }) }).collect();
    for w in ids.windows(2) { let ([a, b], [a1, b1]) = (w[0], w[1]); if up > 0.0 { g.q(a, a1, b1, b) } else { g.q(a, b, b1, a1) } }
}
fn strip_rows(g: &mut Geo, rows: &[Vec<u32>], flip: bool) { for w in rows.windows(2) { let (p, r) = (&w[0], &w[1]); for k in 0..p.len() - 1 { if flip { g.q(p[k + 1], p[k], r[k], r[k + 1]) } else { g.q(p[k], r[k], r[k + 1], p[k + 1]) } } } }

fn hub(g: &mut Geo, r: f64) {
    let (br, bh) = (BOSS_R, BOSS_H); g.tint = [0.74, 0.74, 0.75]; turned(g, &[[br + 0.11, 0.0], [br + 0.10, 0.012], [br + 0.005, 0.016]], 48, None);
    let dome: Vec<[f64; 2]> = (0..=9).map(|k| { let (s, c) = (k as f64 / 9.0 * PI / 2.0).sin_cos(); [(br * c).max(0.001), 0.012 + (bh - 0.012) * s.powf(0.9)] }).collect(); g.lathe(0.0, 0.0, &dome, Lathe { seg: 48, us: Some(R6), ..Default::default() });
    for i in 0..8 { let (s, c) = (i as f64 / 8.0 * TAU + 0.2).sin_cos(); g.dome(c * (br + 0.055), 0.013, s * (br + 0.055), 0.022, 0.014, Ax::Y, 10) }
    // flange, bearing drum and cap underneath
    turned(g, &[[0.001, -T - 0.62], [0.15, -T - 0.60], [0.20, -T - 0.55], [0.20, -T - 0.44], [0.34, -T - 0.40], [0.36, -T - 0.37], [0.36, -T - 0.16], [0.62, -T - 0.10], [0.66, -T - 0.07], [0.66, -T]], 40, Some(&|y| 0.55 + 0.3 * ((-T - y) * 2.0).min(1.0)));
    for i in 0..6 { let (s, c) = (i as f64 / 6.0 * TAU).sin_cos(); for n in [-1.0, 1.0] {
        let o = 0.02 * n; let q = [(0.3, -T - 0.3), (0.3, -T), (r * 0.78, -T), (r * 0.78, -T - 0.05)].map(|(r, y)| vd(g, DVec3::new(c * r - s * o, y, s * r + c * o), DVec3::new(-s * n, 0.0, c * n), r / 6.0, y / 6.0, 0.6));
        if n > 0.0 { g.q(q[0], q[3], q[2], q[1]) } else { g.q(q[0], q[1], q[2], q[3]) }
    } }
}
fn disc_boards(g: &mut Geo, rad: f64, seed: u32) {
    let mut r = Rng::new(seed); let mut widths = vec![]; let mut x = -rad;
    while x < rad { let w = (0.44 + r.next() * 0.12).min(if rad - x < 0.75 { rad - x } else { 9.0 }); widths.push((x, x + w)); x += w }
    for (x0, x1) in widths {
        let row = (r.next() * 4.99).floor(); let u0 = r.next(); let fl = r.next() > 0.5; let k = 0.9 + r.next() * 0.2; let (c, a, b) = (0.010, x0 + 0.007, x1 - 0.007); let w = b - a; g.tint = [k, k * (0.97 + r.next() * 0.04), k * (0.94 + r.next() * 0.06)];
        let v_of = |s: f64| 1.0 - (row + 0.03 + 0.94 * if fl { 1.0 - s } else { s }) * ROW_H; let zl = |x: f64| (rad * rad - x * x).max(0.02).sqrt(); let m = round(zl((a + b) / 2.0) * 5.0).max(4.0) as usize;
        let cols = [(a, -0.06, -1.0, 0.0, 0.0, 0.35), (a, -c, -1.0, 0.0, 0.0, 0.75), (a + c, 0.0, 0.0, 1.0, c / w, 1.0), (a + w * 0.33, 0.0, 0.0, 1.0, 0.33, 1.0), (a + w * 0.67, 0.0, 0.0, 1.0, 0.67, 1.0), (b - c, 0.0, 0.0, 1.0, 1.0 - c / w, 1.0), (b, -c, 1.0, 0.0, 1.0, 0.75), (b, -0.06, 1.0, 0.0, 1.0, 0.35)];
        let rows: Vec<Vec<u32>> = (0..=m).map(|j| { let s = j as f64 / m as f64 * 2.0 - 1.0; cols.iter().map(|&(x, y, nx, ny, v, ao)| { let z = s * zl(x); g.v(DVec3::new(x, y, z), DVec3::new(nx, ny, 0.0), u0 + z / STRIP_LEN, v_of(v), ao, 0.0) }).collect() }).collect(); strip_rows(g, &rows, true);
    }
    g.tint = [1.0; 3];
}
fn metal_disc(r: f64) -> [(Skin, Geo); 2] {
    let (mut g, mut q) = (Geo::new(), Geo::new()); let (e, rim, inner) = (0.014, 0.24, 0.62);
    annulus(&mut q, inner, r - rim, -0.004, 1.0 / 1.5, 1.0, 1.0, 1.0); let g_ = &mut g;
    annulus(g_, BOSS_R + 0.08, inner - 0.008, 0.0, 0.0, 1.0, 1.0, 1.0); turned(g_, &[[inner, -0.005], [inner - 0.008, 0.0]], SEG, None); turned(g_, &[[r - rim + 0.008, 0.0], [r - rim, -0.005]], SEG, None);
    annulus(g_, r - rim + 0.008, r - e, 0.0, 0.0, 1.0, 1.0, 1.0); turned(g_, &[[r, -e], [r - e * 0.3, -e * 0.3], [r - e, 0.0]], SEG, None); turned(g_, &[[r, -0.075], [r, -e]], SEG, None);
    paint(g_, 0.25); turned(g_, &[[r + 0.004, -0.225], [r + 0.006, -0.215], [r + 0.006, -0.085], [r + 0.004, -0.075]], SEG, None); bare(g_); turned(g_, &[[r - e, -T], [r, -T + e], [r, -0.225]], SEG, None);
    annulus(g_, 0.3, r - e, -T, 0.0, -1.0, 0.8, 0.4);
    for i in 0..40 { let (s, c) = ((i as f64 + 0.5) / 40.0 * TAU).sin_cos(); g_.dome(c * (r - rim * 0.5), 0.0, s * (r - rim * 0.5), 0.026, 0.012, Ax::Y, 12) }
    for i in 0..16 { let (s, c) = (i as f64 / 16.0 * TAU).sin_cos(); g_.dome(c * (inner - 0.1), 0.0, s * (inner - 0.1), 0.022, 0.010, Ax::Y, 12) }
    hub(g_, r); [(Skin::Chequer, q), (Skin::Steel, g)]
}
fn wood_disc(r: f64, seed: u32) -> [(Skin, Geo); 2] {
    let (mut g, mut w) = (Geo::new(), Geo::new()); let rim = 0.17; disc_boards(&mut w, r - rim + 0.02, seed); paint(&mut w, 0.55);
    let sg = SEG.div_ceil(10); let prof = [(r - rim, -0.03, -1.0, 0.0, 0.0, 0.5), (r - rim, 0.0, -0.7, 0.7, 0.02, 0.8), (r - rim + 0.010, 0.007, 0.0, 1.0, 0.06, 1.0), (r - 0.02, 0.007, 0.0, 1.0, 0.60, 1.0), (r, -0.012, 0.7, 0.7, 0.66, 1.0), (r, -T + 0.015, 1.0, 0.0, 0.97, 0.8), (r - 0.015, -T, 0.7, -0.7, 1.0, 0.6)];
    for k in 0..10 { let row = (k % 5) as f64; let u0 = k as f64 * 0.173;
        let rows: Vec<Vec<u32>> = (0..=sg).map(|i| { let t = (k as f64 + 0.004 + i as f64 / sg as f64 * 0.992) / 10.0 * TAU; let (s, c) = t.sin_cos(); let end = i == 0 || i == sg;
            prof.iter().map(|&(rr, y, nr, ny, vv, ao)| w.v(DVec3::new(c * rr, y, s * rr), DVec3::new(c * nr, ny, s * nr), u0 + t * r / STRIP_LEN, 1.0 - (row + 0.04 + 0.92 * vv) * ROW_H, ao * if end { 0.75 } else { 1.0 }, 0.55 + if end { 0.35 } else { 0.0 })).collect() }).collect(); strip_rows(&mut w, &rows, true); }
    bare(&mut w); w.tint = [0.62, 0.56, 0.5]; annulus(&mut w, 0.3, r - 0.015, -T, 1.0 / 15.0, -1.0, 0.8, 0.8);
    for x in [-0.95, 0.95] { w.m = shift(1.65, -T, x) * DMat4::from_rotation_y(FRAC_PI_2); w.timber(3.3, 0.26, 0.1, Timber { row: 1.0, bottom: true, seed: 3.0 + x, ..Default::default() }) }
    hub(&mut g, r); g.tint = [0.13, 0.12, 0.115]; let mut n = Rng::new(77);
    for z in [-0.95, 0.95] { for i in 0..15 { let q = -1.75 + i as f64 * 0.25; if q.hypot(z) < r - rim - 0.05 { let x = q + (n.next() - 0.5) * 0.05; let z = z + (n.next() - 0.5) * 0.04; g.dome(x, -0.001, z, 0.016, 0.004, Ax::Y, 8) } } }
    [(Skin::Wood, w), (Skin::Steel, g)]
}

#[allow(clippy::too_many_arguments)]
fn chain_link(g: &mut Geo, y: f64, z: f64, l: f64, w: f64, r: f64, turn: bool, seg: usize, sides: usize) {
    let (h, n, c) = ((l - w) / 2.0, seg / 2, (w - 2.0 * r) / 2.0); let mut pts = vec![];
    for k in 0..2 { for i in 0..=n { let (s, co) = ((k as f64 + i as f64 / n as f64) * PI).sin_cos(); let (a, b) = (co * c, s * c + if k == 1 { -h } else { h }); pts.push(if turn { DVec3::new(a, y + b, z) } else { DVec3::new(0.0, y + b, z + a) }) } } pts.push(pts[0]);
    g.tube(&pts, r, Tube { sides, u_len: 0.5, closed: true, up: Some(if turn { DVec3::Z } else { DVec3::X }) });
}
fn wob(t: f64, z: f64) -> f64 { 1.0 + 0.035 * (2.0 * t + 1.0).sin() + 0.02 * (3.0 * t + z * 1.5).sin() + 0.012 * (5.0 * t + 2.0).sin() }
/// Area-weighted smooth normals.
fn smooth_normals(m: &mut Plain) {
    let at = |i: u32| DVec3::from(m.pos[i as usize].map(|v| v as f64)); let mut n = vec![DVec3::ZERO; m.pos.len()];
    for t in m.idx.chunks_exact(3) { let (a, b, c) = (at(t[0]), at(t[1]), at(t[2])); let f = (c - b).cross(a - b); for &i in t { n[i as usize] += f } }
    m.nor = n.into_iter().map(|n| n.normalize_or_zero().as_vec3().to_array()).collect();
}
/// `height`: red channel of bark_h.webp, 256 x 256.
fn bark(height: &[u8]) -> Plain {
    let h = |u: f64, v: f64| { let (u, v) = ((u - u.floor()) * 256.0, (1.0 - (v - v.floor())) * 256.0); let (a, b) = (u as usize, v as usize); let (fu, fv) = (u - a as f64, v - b as f64); let p = |x: usize, y: usize| height[(y & 255) * 256 + (x & 255)] as f64;
        ((p(a, b) * (1.0 - fu) + p(a + 1, b) * fu) * (1.0 - fv) + (p(a, b + 1) * (1.0 - fu) + p(a + 1, b + 1) * fu) * fv) / 255.0 };
    let (n, m) = (120usize, 40usize); let mut o = Plain::default();
    for j in 0..=m { for i in 0..=n { let f = i as f64 / n as f64; let t = f * TAU; let z = (j as f64 / m as f64 * 2.0 - 1.0) * BOB_HALF_THICK; let (u, v) = (f * 2.0, z / 1.35 + 0.4); let e = 1.0 - (z / BOB_HALF_THICK).abs().powi(14) * 0.06; let r = BOB_R * wob(t, z) * e - 0.045 + 0.075 * h(u, v);
        o.pos.push([(t.cos() * r) as f32, (t.sin() * r) as f32, z as f32]); o.uv.push([u as f32, v as f32]) } }
    for j in 0..m { for i in 0..n { let a = (j * (n + 1) + i) as u32; let (b, c) = (a + 1, a + n as u32 + 1); let d = c + 1; o.idx.extend([a, b, d, a, d, c]) } }
    smooth_normals(&mut o); for j in 0..=m { let a = j * (n + 1); let b = a + n; let mid = std::array::from_fn(|k| (o.nor[a][k] + o.nor[b][k]) / 2.0); o.nor[a] = mid; o.nor[b] = mid } o // hide the seam
}
fn log_end() -> Plain {
    let n = 48; let mut o = Plain::default();
    for s in [-1.0, 1.0] { let b = o.pos.len() as u32;
        for f in [0.0, 0.5, 0.93, 1.0] { for i in 0..n { let t = i as f64 / n as f64 * TAU; let (sn, c) = t.sin_cos(); let r = BOB_R * wob(t, s * BOB_HALF_THICK) * 0.985 * f; let z = s * (BOB_HALF_THICK - 0.004 - if f == 1.0 { 0.012 } else { 0.0 });
            o.pos.push([(c * r) as f32, (sn * r) as f32, z as f32]); o.nor.push([0.0, 0.0, s as f32]); o.uv.push([(0.5 + c * f * 0.465 * s) as f32, (0.5 + sn * f * 0.465) as f32]) } }
        for k in 0..3 { for i in 0..n { let j = (i + 1) % n; let (a, c) = (b + k * n + i, b + k * n + j); let (d, e) = (a + n, c + n); o.idx.extend(if s > 0.0 { [a, d, e, a, e, c] } else { [a, e, d, a, c, e] }) } } }
    o
}
/// Straps, eye plates, chains and the turning shaft at the pivot.
fn chains(len: f64) -> Geo {
    let mut g = Geo::new(); let w = 0.055;
    for z in [-0.36, 0.36] {
        let rows: Vec<Vec<u32>> = (0..=64).map(|i| { let t = i as f64 / 64.0 * TAU; let (s, c) = t.sin_cos(); let r = BOB_R * wob(t, z) + 0.012; [(-w, 0.0, -1.0, 0.0), (-w, 0.016, 0.0, 1.0), (w, 0.016, 0.0, 1.0), (w, 0.0, 1.0, 0.0)].iter().map(|&(a, b, nz, nr)| vd(&mut g, DVec3::new(c * (r + b), s * (r + b) - len, z + a), DVec3::new(c * nr, s * nr, nz), t * r / 6.0, a / 3.0, 1.0)).collect() }).collect(); strip_rows(&mut g, &rows, false);
        let top = -len + BOB_R * wob(PI / 2.0, z) + 0.02; for x in [-0.07, 0.07] { g.dome(x, top - 0.012, z, 0.03, 0.022, Ax::Y, 10) }
        chain_link(&mut g, top + 0.05, z, 0.15, 0.13, 0.022, true, 14, 7);
        let (l, wd, r, y0, y1) = (0.20, 0.115, 0.019, top + 0.11, -0.03); let n = round((y1 - y0) / (l - r * 2.3)) as usize; let st = (y1 - y0) / n as f64;
        for i in 0..n { g.tint = [0.92 + (i * 7 % 5) as f64 * 0.03; 3]; chain_link(&mut g, y0 + st * (i as f64 + 0.5), z, l, wd, r, i & 1 == 1, 12, 6) } g.tint = [1.0; 3];
        let ring: Vec<DVec3> = (0..=14).map(|i| { let (s, c) = (i as f64 / 14.0 * TAU).sin_cos(); DVec3::new(c * 0.085, s * 0.085, z) }).collect(); g.tube(&ring, 0.02, Tube { sides: 6, u_len: 0.5, closed: true, up: Some(DVec3::Z) });
    }
    g.m = DMat4::from_rotation_x(FRAC_PI_2); turned(&mut g, &[[0.001, -0.5], [0.05, -0.5], [0.058, -0.49], [0.058, 0.49], [0.05, 0.5], [0.001, 0.5]], 20, None); g
}

/// Upright timber from height a to b with white painted bands.
#[allow(clippy::too_many_arguments)]
fn post(g: &mut Geo, x: f64, a: f64, b: f64, w: f64, bands: &[f64], sd: usize) {
    let mut zs = vec![a]; zs.extend(bands); zs.push(b);
    for (i, p) in zs.windows(2).enumerate() { let white = i & 1 == 1; let len = p[1] - p[0]; g.m = shift(x, p[0], w / 2.0) * DMat4::from_rotation_x(FRAC_PI_2); g.tint = [0.92, 0.86, 0.8]; g.aux = if white { [0.35, 1.0] } else { [0.0; 2] };
        g.timber(len, w, w, Timber { row: (sd % 5) as f64, u0: sd as f64 * 0.31 + p[0] / STRIP_LEN, chamfer: 0.016, rough: 0.3, bottom: true, seed: sd as f64, wear: Some(if white { 0.35 } else { 0.0 }), seg: Some(round(len / 0.5).max(2.0) as usize), ..Default::default() }) }
    bare(g); g.m = DMat4::IDENTITY;
}
fn cap(g: &mut Geo, x: f64, y: f64, w: f64) {
    let c = w / 2.0 + 0.02; let p = [[-c, -c], [c, -c], [c, c], [-c, c]];
    for i in 0..4 { for (h0, h1, k0, k1, ny) in [(0.0, 0.03, 1.0, 1.0, 0.0), (0.03, 0.10, 1.0, 0.02, 1.2)] {
        let (a, b) = (p[i], p[(i + 1) % 4]); let n = DVec3::new((a[0] + b[0]) / 2.0 / c, ny, (a[1] + b[1]) / 2.0 / c) / f64::hypot(1.0, ny);
        let q = [(a, h0, k0), (a, h1, k1), (b, h1, k1), (b, h0, k0)].map(|(p, h, k): ([f64; 2], f64, f64)| vd(g, DVec3::new(x + p[0] * k, y + h, p[1] * k), n, (p[0] + p[1]) / 6.0, h / 6.0, 1.0)); g.q(q[0], q[1], q[2], q[3]);
    } }
}
fn gantry() -> (Geo, Geo) {
    let (mut gw, mut gs) = (Geo::new(), Geo::new()); let (px, y0, yt) = (3.42, 0.72 - 8.4, 0.30); // heights are relative to the pivot
    let rod = |g: &mut Geo, a: [f64; 2], b: [f64; 2]| g.tube(&[DVec3::new(a[0], a[1], 0.0), DVec3::new(b[0], b[1], 0.0)], 0.024, Tube { sides: 10, u_len: 0.6, closed: false, up: None });
    for s in [-1.0, 1.0] { let x = s * px; post(&mut gw, x, y0 + 0.1, yt - 0.12, 0.19, &[y0 + 0.55, y0 + 0.85, -3.9, -3.6, -0.75, -0.45], if s > 0.0 { 2 } else { 4 });
        for (w, h, y) in [(0.25, 0.05, 0.0), (0.225, 0.30, 0.28)] { gs.m = shift(x, y0 + 0.06 + y, w / 2.0); gs.plate(w, w, h, NO_PLATE) } // foot shoe
        gs.m = shift(x, yt - 0.02, 0.115); gs.plate(0.23, 0.23, 0.22, Plate { chamfer: 0.01, ..NO_PLATE }); gs.m = DMat4::IDENTITY;
        for y in [y0 + 0.2, yt - 0.13] { for z in [-1.0, 1.0] { for q in [-0.06, 0.06] { gs.dome(x + q, y, z * 0.115, 0.018, 0.012, if z > 0.0 { Ax::Z } else { Ax::NegZ }, 8) } } }
        cap(&mut gs, x, yt, 0.19); rod(&mut gs, [x - s * 0.1, -0.72], [x - s * 0.85, yt - 0.02]); rod(&mut gs, [x - s * 0.1, y0 + 0.75], [x - s * 0.8, y0 + 0.12]); }
    let mut tube_x = |a: f64, b: f64, r: f64| gs.tube(&[a, a + 0.001, b - 0.001, b].map(|x| DVec3::new(x, yt - 0.1, 0.0)), r, Tube { sides: 24, u_len: 1.6, closed: false, up: None });
    tube_x(-px + 0.1, px - 0.1, 0.085); for x in [-1.6, 1.6, -0.35, 0.35] { tube_x(x - 0.03, x + 0.03, 0.096) }
    for z in [-0.30, 0.30] { gs.m = shift(0.0, 0.12, z + 0.03); gs.plate(0.2, 0.06, 0.22, NO_PLATE) } gs.m = shift(0.0, 0.17, 0.36); gs.plate(0.26, 0.72, 0.06, Plate { chamfer: 0.01, ..NO_PLATE });
    gs.m = shift(-px - 0.16, y0 + 0.06, 0.0) * DMat4::from_rotation_y(-FRAC_PI_2); let (h, w, t) = (0.2, 0.08, 0.016);
    gs.prism(&[[-w, 0.0, 1.0], [-w, -t, 1.0], [-t / 2.0, -t, 0.7], [-t / 2.0, -h + t, 0.7], [-w, -h + t, 1.0], [-w, -h, 1.0], [w, -h, 1.0], [w, -h + t, 1.0], [t / 2.0, -h + t, 0.7], [t / 2.0, -t, 0.7], [w, -t, 1.0], [w, 0.0, 1.0]], 2.0 * px + 0.32, 1, 0.004, R6);
    (gw, gs)
}
pub const GATE_X: f64 = 1.6 + 0.14; pub const GATE_H: f64 = 2.95;
fn sag(u: f64, low: bool) -> DVec3 { let k = u * 2.0 - 1.0; let (y, d) = if low { (0.30, 0.30) } else { (0.22, 0.10) }; DVec3::new(k * (GATE_X + 0.02), GATE_H - y - d * (1.0 - k * k), 0.0) }
fn gate() -> [(Skin, Geo); 3] {
    let (mut gt, mut gm, mut gr) = (Geo::new(), Geo::new(), Geo::new()); let gh = GATE_H; let rope = |sides, u_len| Tube { sides, u_len, closed: false, up: None };
    for s in [-1.0, 1.0] { let x = s * GATE_X; post(&mut gt, x, 0.0, gh, 0.2, &[0.16, 0.5, gh - 0.5, gh - 0.16], if s > 0.0 { 1 } else { 3 }); cap(&mut gm, x, gh, 0.2);
        gm.m = shift(x, 0.02, 0.16); gm.plate(0.32, 0.32, 0.02, Plate { chamfer: 0.006, bottom: false, ..NO_PLATE }); gm.m = DMat4::IDENTITY; for a in [-1.0, 1.0] { for b in [-1.0, 1.0] { gm.dome(x + a * 0.13, 0.02, b * 0.13, 0.018, 0.012, Ax::Y, 8) } }
        let hook: Vec<DVec3> = (0..=14).map(|i| { let t = i as f64 / 14.0; DVec3::new(x + s * (0.09 + 0.34 * (t * 1.9).sin()), gh - 0.72 + 0.26 * (t * 2.5).sin(), 0.0) }).collect(); gm.tube(&hook, 0.015, Tube { up: Some(DVec3::Z), ..rope(8, 0.5) });
        for y in [gh - 0.22, gh - 0.3] { let c: Vec<DVec3> = (0..=24).map(|i| { let (sn, c) = (i as f64 / 24.0 * TAU).sin_cos(); DVec3::new(x + (c * 0.16).clamp(-0.108, 0.108), y, (sn * 0.16).clamp(-0.108, 0.108)) }).collect(); gr.tube(&c, 0.02, rope(7, 0.28)) } }
    for low in [false, true] { let p: Vec<DVec3> = (0..=40).map(|i| sag(i as f64 / 40.0, low)).collect(); gr.tube(&p, 0.018, rope(7, 0.26)) }
    [(Skin::Wood, gt), (Skin::Satin, gm), (Skin::Rope, gr)]
}
fn flags() -> Plain {
    let (nf, nx, ny) = (13, 6usize, 8usize); let mut o = Plain::default();
    for f in 0..nf { let f = f as f64; let c = (f + 0.75) / (nf as f64 + 0.5); let b0 = o.pos.len();
        for j in 0..=ny { for i in 0..=nx { let v = j as f64 / ny as f64; let w = (i as f64 / nx as f64 - 0.5) * 2.0 * 0.125 * (1.0 - v * 0.97); let s = sag(c + w / (2.0 * GATE_X), true);
            o.pos.push([s.x as f32, (s.y - v * 0.40 - 0.008) as f32, 0.0]); o.uv.push([(w * 3.0 + f * 0.37) as f32, v as f32]); o.flap.push([v as f32, (f * 1.7 + w * 5.0) as f32]) } }
        for j in 0..ny { for i in 0..nx { let a = (b0 + j * (nx + 1) + i) as u32; let n = nx as u32; o.idx.extend([a, a + n + 1, a + n + 2, a, a + n + 2, a + 1]) } } }
    smooth_normals(&mut o); o
}
/// The turning discs of one course.
pub fn discs(level: &Level) -> Vec<[(Skin, Geo); 2]> { level.turntables.iter().enumerate().map(|(i, d)| if d.mat == Mat::Metal { metal_disc(d.radius) } else { wood_disc(d.radius, 11 + i as u32) }).collect() }
/// Everything that looks the same on every course.
pub fn build(bark_height: &[u8]) -> Props {
    let (gantry_wood, gantry_steel) = gantry();
    Props { bark: bark(bark_height), log_end: log_end(), chains: chains(LOG_LENGTH), gantry_wood, gantry_steel, gate: gate(), flags: flags() }
}
