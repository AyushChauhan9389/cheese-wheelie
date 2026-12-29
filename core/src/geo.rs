//! Mesh builder: chamfered, worn-edge timbers, swept profiles, plates, domes, tubes and lathes.
//! One port of js/world-geo.js and js/props-geo.js, which were near-identical copies.
use glam::{DMat3, DMat4, DVec3};
use std::f64::consts::PI;

pub const ROWS: f64 = 6.0;
pub const ROW_H: f64 = 438.0 / 3072.0;
pub const STRIP_LEN: f64 = 15.0;

/// Mulberry32, so that every generated detail lands where it did in the web game.
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self { Rng(seed) }
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5); let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}
/// Math.round: halves go up.
pub fn round(x: f64) -> f64 { (x + 0.5).floor() }
fn hash1(i: f64, s: f64) -> f64 { let x = (i * 127.1 + s * 311.7).sin() * 43758.5453; x - x.floor() }
fn noise1(x: f64, s: f64) -> f64 { let i = x.floor(); let f = x - i; let u = f * f * (3.0 - 2.0 * f); hash1(i, s) * (1.0 - u) + hash1(i + 1.0, s) * u }

/// Translate, then rotate in Y, X, Z order (three's 'YXZ' Euler).
pub fn place(x: f64, y: f64, z: f64, ry: f64, rx: f64, rz: f64) -> DMat4 {
    DMat4::from_translation(DVec3::new(x, y, z)) * DMat4::from_rotation_y(ry) * DMat4::from_rotation_x(rx) * DMat4::from_rotation_z(rz)
}

#[derive(Clone, Copy)]
pub enum Ax { Y, X, NegX, Z, NegZ }
impl Ax {
    fn map(self, a: f64, b: f64, c: f64) -> DVec3 { match self { Ax::Y => DVec3::new(a, b, c), Ax::X => DVec3::new(b, a, -c), Ax::NegX => DVec3::new(-b, a, c), Ax::Z => DVec3::new(a, -c, b), Ax::NegZ => DVec3::new(a, c, -b) } }
}
#[derive(Clone, Copy)]
pub struct Timber { pub row: f64, pub u0: f64, pub flip: bool, pub vflip: bool, pub chamfer: f64, pub rough: f64, pub seg: Option<usize>, pub bottom: bool, pub seed: f64, pub wear: Option<f64> }
impl Default for Timber { fn default() -> Self { Timber { row: 0.0, u0: 0.0, flip: false, vflip: false, chamfer: 0.018, rough: 0.6, seg: None, bottom: false, seed: 1.0, wear: None } } }
#[derive(Clone, Copy)]
pub struct Plate<'a> { pub chamfer: f64, pub us: f64, pub uo: [f64; 2], pub nx: usize, pub nz: Option<usize>, pub bottom: bool, pub sides: bool, pub wear: Option<&'a dyn Fn(f64) -> f64> }
impl Default for Plate<'_> { fn default() -> Self { Plate { chamfer: 0.015, us: 1.0 / 6.0, uo: [0.0; 2], nx: 4, nz: None, bottom: false, sides: true, wear: None } } }
#[derive(Clone, Copy)]
pub struct Tube { pub sides: usize, pub u_len: f64, pub closed: bool, pub up: Option<DVec3> }
#[derive(Clone, Copy, Default)]
pub struct Lathe<'a> { pub seg: usize, pub us: Option<f64>, pub row: f64, pub u0: f64, pub ao: Option<&'a dyn Fn(f64) -> f64> }
/// A flat strip of a swept outline: ends, light, and optional normals at each end.
struct Seg { a: [f64; 2], b: [f64; 2], ao: f64, n0: [f64; 2], n1: [f64; 2] }

#[derive(Clone, Default)]
pub struct Geo { pub pos: Vec<DVec3>, pub nor: Vec<DVec3>, pub uv: Vec<[f32; 2]>, pub tint_ao: Vec<[f32; 4]>, pub wear_paint: Vec<[f32; 2]>, pub idx: Vec<u32>,
    pub m: DMat4, pub pre: DMat4, /// (turn direction, radius): wraps -Z travel around a curve
    pub bend: Option<(f64, f64)>, /// height gained per unit of travel
    pub climb: f64, pub tint: [f64; 3], pub aux: [f64; 2] }

impl Geo {
    pub fn new() -> Self { Geo { m: DMat4::IDENTITY, pre: DMat4::IDENTITY, tint: [1.0; 3], ..Default::default() } }
    #[allow(clippy::too_many_arguments)]
    pub fn v(&mut self, p: DVec3, n: DVec3, u: f64, w: f64, ao: f64, wear: f64) -> u32 {
        let mut p = self.pre.transform_point3(p); let mut n = self.pre.transform_vector3(n).normalize();
        if self.climb != 0.0 { p.y -= p.z * self.climb }
        if let Some((sg, radius)) = self.bend {
            let (q, c) = (sg * -p.z / radius).sin_cos(); let d = p.x - sg * radius;
            p = DVec3::new(sg * radius + d * c, p.y, d * q); n = DVec3::new(n.x * c - n.z * q, n.y, n.x * q + n.z * c);
        }
        self.pos.push(self.m.transform_point3(p));
        self.nor.push((DMat3::from_mat4(self.m).inverse().transpose() * n).normalize());
        self.uv.push([u as f32, w as f32]); let t = self.tint;
        self.tint_ao.push([t[0] as f32, t[1] as f32, t[2] as f32, ao as f32]); self.wear_paint.push([wear as f32, self.aux[1] as f32]);
        self.pos.len() as u32 - 1
    }
    pub fn q(&mut self, a: u32, b: u32, c: u32, d: u32) { self.idx.extend([a, b, c, a, c, d]) }
    /// Makes every triangle face the way its vertex normals point.
    pub fn fix_winding(&mut self) {
        for t in self.idx.chunks_exact_mut(3) {
            let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let face = (self.pos[b] - self.pos[a]).cross(self.pos[c] - self.pos[a]);
            if face.dot(self.nor[a] + self.nor[b] + self.nor[c]) < 0.0 { t.swap(1, 2) }
        }
    }

    /// A timber from z=0 to z=-len, x in [-w/2, w/2], top at y=0.
    pub fn timber(&mut self, len: f64, w: f64, t: f64, o: Timber) {
        let (c0, rough, sd) = (o.chamfer, o.rough, o.seed); let seg = o.seg.unwrap_or_else(|| round(len / 0.45).max(2.0) as usize);
        let v_of = |s: f64| { let mut s = s.abs(); if s > 1.0 { s = 2.0 - s } s = 0.03 + 0.94 * s; if o.vflip { s = 1.0 - s } 1.0 - (o.row + s) * ROW_H };
        let mut zs = vec![0.0, c0]; for k in 1..seg { zs.push(c0 + (len - 2.0 * c0) * k as f64 / seg as f64) } zs.extend([len - c0, len]);
        let edge = |z: f64, s: f64| c0 * (1.0 - rough * 0.6 + rough * 2.2 * noise1(z, s).powi(2));
        let wander = |z: f64, s: f64| (noise1(z * 1.1, s) - 0.5) * 0.012 * rough;
        let (l, r, up, dn) = (DVec3::NEG_X, DVec3::X, DVec3::Y, DVec3::NEG_Y); let p = DVec3::new;
        let mut prev: Option<Vec<u32>> = None; let mut ends = vec![];
        for (k, &z) in zs.iter().enumerate() {
            let end = k == 0 || k == zs.len() - 1; let drop = if end { c0 } else { 0.0 };
            let (cl, cr) = (edge(z * 2.3 + 7.0, sd), edge(z * 2.1 + 91.0, sd + 5.0));
            let (xl, xr) = (-w / 2.0 + wander(z, sd + 9.0), w / 2.0 + wander(z, sd + 19.0));
            let u = o.u0 + if o.flip { -1.0 } else { 1.0 } * z / STRIP_LEN; let st = t / 1.5; let wr = o.wear.unwrap_or(self.aux[0]);
            let mut row = vec![
                self.v(p(xl, -t, -z), l, u, v_of(st), 0.45, 0.0), self.v(p(xl, -cl - drop, -z), l, u, v_of(0.004), 0.8, 0.0),
                self.v(p(xl + cl, -drop, -z), up, u, v_of(cl / w), 1.0, wr), self.v(p(0.0, -drop, -z), up, u, v_of(0.5), 1.0, wr), self.v(p(xr - cr, -drop, -z), up, u, v_of(1.0 - cr / w), 1.0, wr),
                self.v(p(xr, -cr - drop, -z), r, u, v_of(0.996), 0.8, 0.0), self.v(p(xr, -t, -z), r, u, v_of(1.0 - st), 0.45, 0.0)];
            if o.bottom { row.push(self.v(p(xr, -t, -z), dn, u, v_of(1.0), 0.5, 0.0)); row.push(self.v(p(xl, -t, -z), dn, u, v_of(0.0), 0.5, 0.0)); }
            if end { ends.push((xl, xr, cl, cr, z)) }
            if let Some(q) = prev { for j in 0..6 { self.q(q[j], q[j + 1], row[j + 1], row[j]) } if o.bottom { self.q(q[7], q[8], row[8], row[7]) } }
            prev = Some(row);
        }
        for (k, (xl, xr, cl, cr, z)) in ends.into_iter().enumerate() { // end grain
            let nz = if k == 1 { -DVec3::Z } else { DVec3::Z }; let tile = (hash1(sd + k as f64, 3.0) * 9.0).floor();
            let sc = 0.9 / 9.0 / (xr - xl).max(1.5); let u1 = tile / 9.0 + 0.008 + hash1(sd, 8.0) * 0.02; let v1 = 1.0 - (6.0 + 0.1) * ROW_H;
            let f = [(xl, -t, 0.5), (xl, -cl - c0, 0.9), (xl + cl, -c0, 1.0), (xr - cr, -c0, 1.0), (xr, -cr - c0, 0.9), (xr, -t, 0.5)]
                .map(|(x, y, ao)| self.v(p(x, y, -z), nz, u1 + (x - xl) * sc, v1 + y / 1.5 * ROW_H * 0.8, ao, 0.0));
            for (x, y, w) in [(0, 2, 1), (0, 3, 2), (0, 4, 3), (0, 5, 4)] { if k == 1 { self.idx.extend([f[x], f[w], f[y]]) } else { self.idx.extend([f[x], f[y], f[w]]) } }
        }
    }

    /// Sweeps a closed outline (counter-clockwise from +z; third value is light) along z=0..-len, with small bevels and end caps.
    pub fn prism(&mut self, poly: &[[f64; 3]], len: f64, seg: usize, bevel: f64, us: f64) {
        let n = poly.len(); let at = |i: usize| [poly[i % n][0], poly[i % n][1]];
        let edge = |i: usize| { let (a, c) = (at(i), at(i + 1)); let l = (c[0] - a[0]).hypot(c[1] - a[1]); let l = if l == 0.0 { 1.0 } else { l }; [(c[0] - a[0]) / l, (c[1] - a[1]) / l, l] };
        let mut segs = vec![];
        for i in 0..n {
            let (e, e2, a, c, ao) = (edge(i), edge(i + 1), at(i), at(i + 1), poly[i][2]); let b = bevel.min(e[2] * 0.3).min(e2[2] * 0.3); let (n0, n1) = ([e[1], -e[0]], [e2[1], -e2[0]]);
            let stop = [c[0] - e[0] * b, c[1] - e[1] * b];
            segs.push(Seg { a: [a[0] + e[0] * b, a[1] + e[1] * b], b: stop, ao, n0, n1: n0 });
            segs.push(Seg { a: stop, b: [c[0] + e2[0] * b, c[1] + e2[1] * b], ao, n0, n1 });
        }
        let mut per = 0.0;
        for s in &segs {
            let l = (s.b[0] - s.a[0]).hypot(s.b[1] - s.a[1]); let mut prev: Option<[u32; 2]> = None;
            for k in 0..=seg {
                let z = k as f64 / seg as f64 * len; let u = z * us;
                let p = self.v(DVec3::new(s.a[0], s.a[1], -z), DVec3::new(s.n0[0], s.n0[1], 0.0), u, per * us, s.ao, self.aux[0]);
                let q = self.v(DVec3::new(s.b[0], s.b[1], -z), DVec3::new(s.n1[0], s.n1[1], 0.0), u, (per + l) * us, s.ao, self.aux[0]);
                if let Some(a) = prev { self.q(a[0], a[1], q, p) } prev = Some([p, q]);
            }
            per += l;
        }
        let tris = triangulate(&(0..n).map(at).collect::<Vec<_>>());
        for (z, nz) in [(0.0, 1.0), (len, -1.0)] {
            let ids: Vec<u32> = (0..n).map(|i| { let p = at(i); self.v(DVec3::new(p[0], p[1], -z), DVec3::Z * nz, p[0] * us, p[1] * us, 0.9, self.aux[0]) }).collect();
            for t in &tris { self.idx.extend(if nz < 0.0 { [ids[t[0]], ids[t[2]], ids[t[1]]] } else { [ids[t[0]], ids[t[1]], ids[t[2]]] }) }
        }
    }

    /// Plate with a chamfered rim, top at y=0: x in [-w/2, w/2], z in [0, -len].
    pub fn plate(&mut self, w: f64, len: f64, t: f64, o: Plate) {
        let (c, nx) = (o.chamfer, o.nx); let nz = o.nz.unwrap_or_else(|| round(len / 0.8).max(1.0) as usize);
        let mut at = |x: f64, z: f64, y: f64, n: DVec3, ao: f64| { let wear = match o.wear { Some(f) if n.y > 0.5 => f(x), _ => 0.0 }; self.v(DVec3::new(x, y, -z), n, o.uo[0] + x * o.us, o.uo[1] + z * o.us, ao, wear) };
        let mut quads = vec![]; let mut g = vec![];
        for j in 0..=nz { for i in 0..=nx { g.push(at(-w / 2.0 + c + (w - 2.0 * c) * i as f64 / nx as f64, c + (len - 2.0 * c) * j as f64 / nz as f64, 0.0, DVec3::Y, 1.0)) } }
        for j in 0..nz { for i in 0..nx { let k = j * (nx + 1) + i; quads.push([g[k], g[k + 1], g[k + nx + 2], g[k + nx + 1]]) } }
        if o.sides { for (x0, z0, x1, z1, n) in [(-w / 2.0, 0.0, w / 2.0, 0.0, DVec3::Z), (w / 2.0, len, -w / 2.0, len, -DVec3::Z), (w / 2.0, 0.0, w / 2.0, len, DVec3::X), (-w / 2.0, len, -w / 2.0, 0.0, -DVec3::X)] {
            let ix = |x: f64| x + if n.x != 0.0 { -n.x * c } else if x > 0.0 { -c } else { c };
            let iz = |z: f64| if n.x != 0.0 { if z > len / 2.0 { z - c } else { z + c } } else { z + n.z * c };
            let (a, b) = (at(ix(x0), iz(z0), 0.0, DVec3::Y, 1.0), at(ix(x1), iz(z1), 0.0, DVec3::Y, 1.0));
            let (d, e) = (at(x0, z0, -c, n, 0.95), at(x1, z1, -c, n, 0.95)); let (f, h) = (at(x0, z0, -t, n, 0.6), at(x1, z1, -t, n, 0.6));
            quads.push([a, d, e, b]); quads.push([d, f, h, e]);
        } }
        if o.bottom { let [a, b, d, e] = [(-w / 2.0, 0.0), (w / 2.0, 0.0), (w / 2.0, len), (-w / 2.0, len)].map(|(x, z)| at(x, z, -t, -DVec3::Y, 0.5)); quads.push([e, d, b, a]); }
        for [a, b, c, d] in quads { self.q(a, b, c, d) }
    }

    /// Rivet or nail head.
    pub fn dome(&mut self, x: f64, y: f64, z: f64, r: f64, h: f64, ax: Ax, seg: usize) {
        let us = 1.0 / 6.0; let (u, w) = (x * us + z * us * 0.3, z * us + y * us); let o = DVec3::new(x, y, z); let mut id = vec![];
        for (rr, hh, nr, nh) in [(1.0, 0.0, 0.9, 0.45), (0.8, 0.62, 0.7, 0.72), (0.42, 0.93, 0.35, 0.94)] { for k in 0..seg {
            let (s, c) = (k as f64 / seg as f64 * PI * 2.0).sin_cos();
            id.push(self.v(o + ax.map(c * rr * r, hh * h, s * rr * r), ax.map(c * nr, nh, s * nr), u + c * rr * r * us, w + s * rr * r * us, if hh != 0.0 { 1.0 } else { 0.6 }, self.aux[0]));
        } }
        let top = self.v(o + ax.map(0.0, h, 0.0), ax.map(0.0, 1.0, 0.0), u, w, 1.0, self.aux[0]);
        for k in 0..seg { let l = (k + 1) % seg; for j in 0..2 { self.q(id[j * seg + k], id[(j + 1) * seg + k], id[(j + 1) * seg + l], id[j * seg + l]) } self.idx.extend([id[2 * seg + k], top, id[2 * seg + l]]) }
    }

    pub fn tube(&mut self, pts: &[DVec3], r: f64, o: Tube) {
        let n = pts.len(); let mut prev: Option<Vec<u32>> = None; let mut len = 0.0;
        for k in 0..n {
            let a = pts[if o.closed && k == 0 { n - 2 } else { k.saturating_sub(1) }]; let b = pts[if o.closed && k == n - 1 { 1 } else { (k + 1).min(n - 1) }];
            let t = (b - a).normalize(); let up = o.up.unwrap_or(if t.y.abs() > 0.95 { DVec3::X } else { DVec3::Y });
            let x = t.cross(up).normalize(); let y = x.cross(t); if k > 0 { len += pts[k].distance(pts[k - 1]) }
            let row: Vec<u32> = (0..=o.sides).map(|j| { let (s, c) = (j as f64 / o.sides as f64 * PI * 2.0).sin_cos(); let n = x * c + y * s; self.v(pts[k] + n * r, n, len / o.u_len, j as f64 / o.sides as f64, 1.0, self.aux[0]) }).collect();
            if let Some(p) = prev { for j in 0..o.sides { self.q(p[j], p[j + 1], row[j + 1], row[j]) } } prev = Some(row);
        }
    }

    /// Surface of revolution about Y; `prof` is [radius, height] from bottom to top.
    pub fn lathe(&mut self, x: f64, z: f64, prof: &[[f64; 2]], o: Lathe) {
        let mut rows: Vec<Vec<u32>> = vec![];
        for (k, &[r, y]) in prof.iter().enumerate() {
            let (a, b) = (prof[k.saturating_sub(1)], prof[(k + 1).min(prof.len() - 1)]); let (nr, ny) = (b[1] - a[1], -(b[0] - a[0])); let l = nr.hypot(ny); let l = if l == 0.0 { 1.0 } else { l }; let (nr, ny) = (nr / l, ny / l);
            rows.push((0..=o.seg).map(|j| {
                let f = j as f64 / o.seg as f64; let t = f * PI * 2.0; let (s, c) = t.sin_cos();
                let (u, v) = match o.us { Some(us) => (t * r * us, y * us), None => (o.u0 + y / STRIP_LEN, 1.0 - (o.row + 0.05 + 0.9 * (1.0 - 2.0 * f).abs()) * ROW_H) };
                self.v(DVec3::new(x + c * r, y, z + s * r), DVec3::new(c * nr, ny, s * nr), u, v, o.ao.map_or(1.0, |f| f(y)), self.aux[0])
            }).collect());
        }
        for w in rows.windows(2) { for j in 0..o.seg { self.q(w[0][j], w[1][j], w[1][j + 1], w[0][j + 1]) } }
    }
}

/// Ear clipping for the small outlines used here (counter-clockwise result).
fn triangulate(p: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let cross = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let area: f64 = (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a[0] * b[1] - b[0] * a[1] }).sum();
    let mut left: Vec<usize> = (0..p.len()).collect(); if area < 0.0 { left.reverse() }
    let mut out = vec![];
    while left.len() > 2 {
        let n = left.len();
        let ear = (0..n).find(|&i| { let t = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]]; let [a, b, c] = t.map(|k| p[k]);
            cross(a, b, c) > 1e-12 && !left.iter().any(|k| !t.contains(k) && { let q = p[*k]; cross(a, b, q) >= 0.0 && cross(b, c, q) >= 0.0 && cross(c, a, q) >= 0.0 }) }).unwrap_or(0);
        out.push([left[(ear + n - 1) % n], left[ear], left[(ear + 1) % n]]); left.remove(ear);
    }
    out
}
