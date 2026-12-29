//! Grooms the mouse: fur strands and whiskers grown from the skin. Ported from js/mouse.js.
use crate::{geo::{Rng, round}, model::Primitive}; use glam::DVec3;
pub const VPH: usize = 7; // vertices per hair

pub struct Skin { pub pos: Vec<f64>, pub nor: Vec<f64>, pub comb: Vec<f64>, pub tint: Vec<f64>, pub len: Vec<f64>, pub white: Vec<f64>, pub ao: Vec<f64>, pub joints: Vec<f64>, pub weights: Vec<f64>, pub index: Vec<u32> }
impl Skin {
    pub fn new(p: &Primitive) -> Self { Skin { pos: p.attr("POSITION"), nor: p.attr("NORMAL"), comb: p.attr("_COMB"), tint: p.attr("_TINT"), len: p.attr("_LEN"), white: p.attr("_WHITE"), ao: p.attr("_AO"), joints: p.attr("JOINTS_0"), weights: p.attr("WEIGHTS_0"), index: p.index() } }
}
/// Packed exactly as the GPU reads it.
#[repr(C)] #[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FurVertex { pub pos: [f32; 3], /// xyz, w = tuft shading
    pub normal: [i8; 4], /// xyz, w = length / 0.1
    pub tangent: [i16; 4], /// along, side, random, lift
    pub aux: [u8; 4], pub coat: [u8; 4], pub joints: [u8; 4], pub weights: [u8; 4] }

fn at(a: &[f64], i: u32) -> DVec3 { DVec3::from_slice(&a[i as usize * 3..]) }
fn unit(v: DVec3) -> DVec3 { let l = v.length(); if l == 0.0 { v } else { v / l } }
fn sstep(a: f64, b: f64, x: f64) -> f64 { let x = ((x - a) / (b - a)).clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }
fn h3(x: i32, y: i32, z: i32) -> u32 {
    let h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ (z as u32).wrapping_mul(1274126177);
    let h = (h ^ (h >> 13)).wrapping_mul(1274126177); h ^ (h >> 16)
}

pub fn grow(s: &Skin, count: usize, seed: u32) -> (Vec<FurVertex>, Vec<u32>) {
    let mut r = Rng::new(seed); let mut cum = vec![]; let mut bristly = vec![]; let mut sum = 0.0;
    for t in s.index.chunks_exact(3) {
        let l = (s.len[t[0] as usize] + s.len[t[1] as usize] + s.len[t[2] as usize]) / 3.0; let (a, b, c) = (at(&s.pos, t[0]), at(&s.pos, t[1]), at(&s.pos, t[2]));
        let area = (b - a).cross(c - a).length() / 2.0; let (mut d, mut kind) = (0.0f64, false);
        if l > 0.0012 { d = (0.04 / l).powf(0.8); if a.y > 0.24 && a.z > -0.3 && a.x.abs() > 0.03 { d *= 0.015 + 0.985 * sstep(0.0055, 0.014, l) } } // ears are almost bare
        else if a.z > 0.40 || (a.y < 0.055 && a.z > -0.3 && a.z < 0.3) { d = 0.10; kind = true } // sparse bristles on the tail and feet
        sum += area * d.min(5.0); cum.push(sum as f32 as f64); bristly.push(kind);
    }
    const ROWS: [f64; VPH] = [0.0, 0.0, 0.34, 0.34, 0.7, 0.7, 1.0]; const PAT: [u32; 15] = [0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5, 4, 5, 6]; const CELL: f64 = 0.026;
    let (mut verts, mut idx) = (Vec::with_capacity(count * VPH), Vec::with_capacity(count * 15));
    for i in 0..count {
        let q = r.next() * sum; let tri = cum[..cum.len() - 1].partition_point(|&c| c < q); let bristle = bristly[tri];
        let (mut u, mut v) = (r.next(), r.next()); if u + v > 1.0 { u = 1.0 - u; v = 1.0 - v } let w = 1.0 - u - v; let id = [s.index[tri * 3], s.index[tri * 3 + 1], s.index[tri * 3 + 2]];
        let mx = |a: &[f64]| a[id[0] as usize] * w + a[id[1] as usize] * u + a[id[2] as usize] * v; let mx3 = |a: &[f64]| at(a, id[0]) * w + at(a, id[1]) * u + at(a, id[2]) * v;
        let p = mx3(&s.pos); let n = unit(mx3(&s.nor)); let mut t = mx3(&s.comb);
        let (mut len, mut col, mut white, ao) = (mx(&s.len), mx3(&s.tint), mx(&s.white), mx(&s.ao));
        let guard = !bristle && r.next() < 0.07; if bristle { len = 0.003 + r.next() * 0.005; col = DVec3::splat(0.8); white = 1.0 }
        len *= (0.72 + r.next() * 0.5) * if guard { 1.3 } else { 1.0 };
        // tufts: tips are drawn towards the nearest jittered cell centre
        let c = (p / CELL).floor().as_ivec3(); let (mut best, mut k, mut tuft) = (1e9, DVec3::ZERO, 0.0);
        for x in -1..2 { for y in -1..2 { for z in -1..2 {
            let g = c + glam::IVec3::new(x, y, z); let h = h3(g.x, g.y, g.z); let j = DVec3::new((h & 255) as f64, ((h >> 8) & 255) as f64, ((h >> 16) & 255) as f64) / 255.0;
            let q = (g.as_dvec3() + j) * CELL - p; let al = q.dot(t); let d = q.length_squared() - 0.93 * al * al;
            if d < best { best = d; k = q; tuft = (h >> 24) as f64 / 255.0 }
        } } }
        k -= n * k.dot(n); let flow = (p.z * 31.0 + p.x * 23.0).sin() * 0.10 + (p.y * 37.0 - p.z * 17.0 + 1.3).sin() * 0.10;
        t += k * if bristle { 0.0 } else { 7.5 * (len / 0.03).min(1.0) }; t += n.cross(t) * (flow + (r.next() - 0.5) * 0.24); t = unit(t - n * t.dot(n));
        let mut acc: Vec<(u8, f64)> = vec![];
        for (vi, bw) in id.into_iter().zip([w, u, v]) { for j in 0..4 { let o = vi as usize * 4 + j; let ww = s.weights[o] * bw; if ww > 0.0 { let b = s.joints[o] as u8; match acc.iter_mut().find(|e| e.0 == b) { Some(e) => e.1 += ww, None => acc.push((b, ww)) } } } }
        acc.sort_by(|a, b| b.1.total_cmp(&a.1)); acc.truncate(4); let ts: f64 = acc.iter().map(|e| e.1).sum();
        let (mut joints, mut wq, mut rem) = ([0u8; 4], [0i32; 4], 255); for (j, e) in acc.iter().enumerate() { joints[j] = e.0; wq[j] = round(e.1 / ts * 255.0) as i32; rem -= wq[j] } wq[0] += rem;
        let rnd = r.next(); let lift = if bristle { 0.12 } else if guard { 0.42 } else { 0.17 + r.next() * 0.19 }; let dark = (1.0 - best / (0.0105 * 0.0105)).clamp(0.0, 1.0) * 0.75 + tuft * 0.25;
        let i8s = |v: f64| (v * 127.0) as i8; let i16s = |v: f64| (v * 32767.0) as i16; let u8s = |v: f64| (v * 255.0) as u8;
        for (j, row) in ROWS.into_iter().enumerate() {
            verts.push(FurVertex { pos: p.as_vec3().to_array(), normal: [i8s(n.x), i8s(n.y), i8s(n.z), i8s(dark)], tangent: [i16s(t.x), i16s(t.y), i16s(t.z), i16s((len / 0.1).clamp(0.0, 1.0))],
                aux: [u8s(row), if j == 6 { 127 } else { (j as u8 & 1) * 255 }, u8s(rnd), u8s(lift)], coat: [u8s(col.x.sqrt()), u8s(col.y.sqrt()), u8s(col.z.sqrt()), (ao * 127.0 + if white > 0.5 { 128.0 } else { 0.0 }) as u8], joints, weights: wq.map(|w| w as u8) });
        }
        idx.extend(PAT.map(|j| (i * VPH) as u32 + j));
    }
    (verts, idx)
}

/// Whisker ribbons; every vertex is bound to the head bone.
#[repr(C)] #[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct WhiskerVertex { pub pos: [f32; 3], pub normal: [f32; 3], pub tangent: [f32; 4], pub aux: [f32; 4] }
pub fn whiskers(s: &Skin) -> (Vec<WhiskerVertex>, Vec<u32>) {
    struct Root { s: f64, y: f64, z: f64, l: f64, up: f64, f: f64, w: f64 } let mut roots = vec![];
    for s in [-1.0, 1.0] { for r in 0..4 { for c in 0..5 { if (r * 5 + c) % 5 == 4 - r { continue } let (r, c) = (r as f64, c as f64);
        roots.push(Root { s, y: 0.118 + r * 0.0085, z: -0.418 + c * 0.0115 + r * 0.002, l: 0.13 + c * 0.052 - (r - 1.4).abs() * 0.016, up: (r - 1.2) * 0.17, f: 0.38 - c * 0.13, w: 1.0 }) } } }
    for s in [-1.0, 1.0] { for i in 0..2 { let i = i as f64; roots.push(Root { s, y: 0.245, z: -0.345 + i * 0.012, l: 0.13 + i * 0.02, up: 0.7, f: 0.0, w: 0.75 }) } }
    let mut r = Rng::new(11); let (mut verts, mut idx) = (vec![], vec![]);
    for q in roots {
        let (mut bi, mut bd) = (0, 1e9); for i in 0..s.pos.len() / 3 { let p = at(&s.pos, i as u32); if p.x * q.s < 0.004 { continue } let d = ((p.x.abs() - 0.05) * 0.25).powi(2) + (p.y - q.y).powi(2) + (p.z - q.z).powi(2); if d < bd { bd = d; bi = i as u32 } }
        let (p, n) = (at(&s.pos, bi), at(&s.nor, bi)); let mut j = |k: f64| (r.next() - 0.5) * k;
        let dy = q.up + j(0.14); let dz = -q.f + 0.25 + j(0.12); let d = unit(unit(DVec3::new(q.s, dy, dz)) + n * 0.25);
        let bend = DVec3::new(j(0.1), -0.30 + j(0.12), 0.34 + j(0.12)); let l = q.l * (0.9 + r.next() * 0.2); let rnd = r.next();
        for i in 0..=12 {
            let t = i as f64 / 12.0; let c = p + d * (l * t) + bend * (l * t * t); let g = unit(d + bend * (2.0 * t)).as_vec3(); let v = verts.len() as u32;
            for e in [0.0, 1.0] { verts.push(WhiskerVertex { pos: c.as_vec3().to_array(), normal: n.as_vec3().to_array(), tangent: [g.x, g.y, g.z, q.w as f32], aux: [t as f32, e, rnd as f32, (q.s * 0.5 + 0.5) as f32] }) }
            if i < 12 { idx.extend([v, v + 1, v + 2, v + 2, v + 1, v + 3]) }
        }
    }
    (verts, idx)
}
