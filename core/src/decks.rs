//! Builds every deck, beam, rail and post from the course layout. Ported from js/world-decks.js.
//! The order of random draws matters: it is what puts every plank and nail in the same place.
use crate::{geo::*, level::*};
use glam::{DMat4, DVec3};
use std::f64::consts::FRAC_PI_2;

const BROWN: [f64; 3] = [0.40, 0.27, 0.185]; const STEEL: [f64; 3] = [0.86, 0.845, 0.82]; const DARK: [f64; 3] = [0.50, 0.50, 0.495];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin { Wood, Paint, Steel, Rope, /// only on gadgets
    Cloth, Belt, Goo, Ice }
pub struct Chunk { pub deck: &'static str, /// index of its surface
    pub surface: usize, pub skin: Skin, pub geo: Geo }
pub struct Decks { pub chunks: Vec<Chunk>, pub lanterns: Vec<DMat4> }

/// Placement and overrides for one board.
#[derive(Clone, Copy, Default)]
struct Board { ry: f64, rz: f64, tint: Option<[f64; 3]>, chamfer: Option<f64>, rough: Option<f64>, seg: Option<usize>, bottom: bool }
struct Builder { r: Rng, g: [Geo; 4], look: Look }
const SIDES: [f64; 2] = [-1.0, 1.0];
fn times(c: [f64; 3], k: f64) -> [f64; 3] { c.map(|v| v * k) }

impl Builder {
    fn put(&mut self, k: Skin, x: f64, y: f64, z: f64, ry: f64, rz: f64) -> &mut Geo { let g = &mut self.g[k as usize]; g.pre = place(x, y, z, ry, 0.0, rz); g }
    fn worn_brown(&mut self) -> [f64; 3] { BROWN.map(|v| v * (0.9 + self.r.next() * 0.2)) }
    #[allow(clippy::too_many_arguments)]
    fn board(&mut self, k: Skin, x: f64, y: f64, z: f64, len: f64, w: f64, t: f64, o: Board) {
        let r = &mut self.r; let row = (r.next() * ROWS).floor(); let whole = row == 0.0 || row == 2.0;
        let u0 = if whole { 0.015 + r.next() * (0.97 - len / STRIP_LEN).max(0.0) } else { r.next() };
        let b = 0.86 + r.next() * 0.26; let warm = (r.next() - 0.5) * 0.08; let flip = !whole && r.next() > 0.5; let vflip = r.next() > 0.5; let seed = (r.next() * 1e6).floor(); let d = Timber::default(); let wood = self.look.wood;
        let g = self.put(k, x, y, z, o.ry, o.rz); g.tint = o.tint.unwrap_or([b * (1.05 + warm), b, b * (0.93 - warm)]); if k == Skin::Wood { for (t, w) in g.tint.iter_mut().zip(wood) { *t *= w } }
        g.timber(len, w, t, Timber { row, u0, flip, vflip, seed, chamfer: o.chamfer.unwrap_or(d.chamfer), rough: o.rough.unwrap_or(d.rough), seg: o.seg, bottom: o.bottom, wear: None });
    }
    /// White painted timber or steel strip.
    #[allow(clippy::too_many_arguments)]
    fn strip(&mut self, metal: bool, x: f64, y: f64, z: f64, len: f64, w: f64, t: f64, o: Board) {
        self.g[Skin::Paint as usize].aux = [0.0, metal as u8 as f64];
        self.board(Skin::Paint, x, y, z, len, w, t, Board { tint: Some(self.look.paint), rough: Some(0.8), chamfer: o.chamfer.or(Some(0.012)), ..o });
        self.g[Skin::Paint as usize].aux = [0.0; 2];
    }
    fn nail(&mut self, x: f64, z: f64, y: f64) { let r = 0.021 + self.r.next() * 0.005; let g = self.put(Skin::Wood, 0.0, 0.0, 0.0, 0.0, 0.0); g.tint = [0.10, 0.095, 0.09]; g.dome(x, y, z, r, 0.005, Ax::Y, 7) }
    fn rivet(&mut self, x: f64, y: f64, z: f64, ax: Ax, r: f64) { let g = self.put(Skin::Steel, 0.0, 0.0, 0.0, 0.0, 0.0); g.tint = STEEL; g.aux = [0.3, 0.0]; g.dome(x, y, z, r, r * 0.5, ax, 8) }
    #[allow(clippy::too_many_arguments)]
    fn plates(&mut self, w: f64, l: f64, z: f64, nx: usize, nz: usize, cheq: bool, rivets: bool, gap: f64) {
        let (pw, pl) = (w / nx as f64, l / nz as f64);
        for i in 0..nx { for j in 0..nz {
            let (cx, cz) = (-w / 2.0 + (i as f64 + 0.5) * pw, z - j as f64 * pl); let b = 0.95 + self.r.next() * 0.08; let uo = [self.r.next(), self.r.next()];
            let g = self.put(Skin::Steel, cx, 0.0, cz - gap / 2.0, 0.0, 0.0); g.tint = times(STEEL, b); g.aux = [0.0, cheq as u8 as f64];
            g.plate(pw - gap, pl - gap, 0.09, Plate { us: if cheq { 1.0 / 2.6 } else { 0.3 }, uo, bottom: true, nx: 3, nz: Some(2), wear: Some(&|x| (-((cx + x) / 0.55).powi(2)).exp() * 0.8), ..Default::default() });
            if rivets {
                let (nxr, nzr) = (round(pw / 0.42).max(2.0) as usize, round(pl / 0.42).max(2.0) as usize);
                for a in 0..=nxr { for e in [0.09, pl - 0.09] { self.rivet(cx - pw / 2.0 + 0.1 + (pw - 0.2) * a as f64 / nxr as f64, 0.0, cz - e, Ax::Y, 0.034) } }
                for a in 1..nzr { for e in SIDES { self.rivet(cx + e * (pw / 2.0 - 0.1), 0.0, cz - 0.09 - (pl - 0.18) * a as f64 / nzr as f64, Ax::Y, 0.034) } }
            }
        } }
    }
    fn grate(&mut self, w: f64, l: f64, z: f64, arc: bool) {
        let (nb, nr) = (round(l / 0.15) as usize, round(w / 0.24) as usize); { let g = &mut self.g[Skin::Steel as usize]; g.tint = STEEL; g.aux = [0.35, 0.0]; }
        for k in 0..=nb { self.put(Skin::Steel, -w / 2.0, 0.0, z - 0.02 - (l - 0.04) * k as f64 / nb as f64, -FRAC_PI_2, 0.0).plate(0.034, w, 0.15, Plate { chamfer: 0.005, nx: 1, nz: Some(1), us: 0.3, ..Default::default() }) }
        let n = if arc { 28 } else { 2 }; let pts: Vec<DVec3> = (0..=n).map(|q| DVec3::new(0.0, -0.02, -l * q as f64 / n as f64)).collect();
        for k in 0..nr { self.put(Skin::Steel, -w / 2.0 + (k as f64 + 0.5) * w / nr as f64, -0.004, z, 0.0, 0.0).tube(&pts, 0.02, Tube { sides: 5, u_len: 3.0, closed: false, up: None }) }
    }
    /// Turned railing or lantern post; returns the lantern's placement on the deck.
    fn post(&mut self, x: f64, z: f64, hh: f64, lamp: bool) -> Option<DMat4> {
        let row = (self.r.next() * ROWS).floor(); let b = 0.85 + self.r.next() * 0.25; let r = if lamp { 0.085 } else { 0.068 };
        let mut prof = vec![[r * 1.45, 0.0], [r * 1.45, 0.05], [r * 1.15, 0.075], [r, 0.12]];
        for k in 1..5 { prof.push([r * (1.0 + (self.r.next() - 0.5) * 0.05), 0.12 + (hh - 0.26) * k as f64 / 5.0]) }
        prof.extend([[r, hh - 0.14], [r * 0.86, hh - 0.125], [r * 0.86, hh - 0.105], [r * 1.05, hh - 0.09], [r * 1.05, hh - 0.03], [r * 0.8, hh - 0.006], [0.0, hh]]);
        let u0 = self.r.next(); let g = self.put(Skin::Wood, x, 0.0, z, 0.0, 0.0); g.tint = [0.50 * b, 0.33 * b, 0.225 * b];
        g.lathe(0.0, 0.0, &prof, Lathe { seg: 14, row, u0, us: None, ao: Some(&|y| (0.55 + y * 1.6).min(1.0)) });
        if lamp { return Some(place(x, hh, z, self.r.next() * 6.0, 0.0, 0.0)) }
        let coil: Vec<DVec3> = (0..=30).map(|k| { let k = k as f64; let (s, c) = (k / 10.0 * 6.283).sin_cos(); DVec3::new(c * (r + 0.018), hh - 0.28 + k / 10.0 * 0.042, s * (r + 0.018)) }).collect();
        self.put(Skin::Rope, x, 0.0, z, 0.0, 0.0).tube(&coil, 0.022, Tube { sides: 6, u_len: 0.28, closed: false, up: None }); None
    }
    fn rail(&mut self, pts: &[[f64; 2]]) {
        const PH: f64 = 0.98;
        for (i, p) in pts.iter().enumerate() {
            self.post(p[0], p[1], PH, false); if i == 0 { continue }
            let a = pts[i - 1]; let len = (p[0] - a[0]).hypot(p[1] - a[1]); let sag = 0.045 * len + 0.03 + self.r.next() * 0.03;
            let c: Vec<DVec3> = (0..=14).map(|k| { let t = k as f64 / 14.0; DVec3::new(a[0] + (p[0] - a[0]) * t, PH - 0.22 - sag * 4.0 * t * (1.0 - t), a[1] + (p[1] - a[1]) * t) }).collect();
            self.put(Skin::Rope, 0.0, 0.0, 0.0, 0.0, 0.0).tube(&c, 0.024, Tube { sides: 7, u_len: 0.3, closed: false, up: None });
        }
    }
}
fn line(a: [f64; 2], b: [f64; 2], odd: bool) -> Vec<[f64; 2]> {
    let mut n = round((b[0] - a[0]).hypot(b[1] - a[1]) / 1.9).max(1.0) as usize; if odd && n.is_multiple_of(2) { n += 1 }
    (0..=n).map(|k| k as f64 / n as f64).map(|t| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]).collect()
}

/// Post positions of each rope run, and how far along the deck its lanterns stand, in the deck's own frame.
type Rails = (Vec<Vec<[f64; 2]>>, Option<f64>);
fn railing(s: &Surface) -> Rails {
    let Kind::Box { length: ln, .. } = s.kind else { return (vec![], None) }; let x = s.width / 2.0 - 0.1;
    let u = |a: f64, b: f64, across: f64, odd: bool| { let mut p = line([-x, a], [-x, across], false); p.extend(line([-x, across], [x, across], odd).into_iter().skip(1)); p.extend(line([x, across], [x, b], false).into_iter().skip(1)); p };
    match s.rail {
        Rail::None => (vec![], None),
        Rail::Start => { let b = -(ln - 2.6); (vec![u(b, b, -0.14, true)], Some(ln - 0.22)) }
        Rail::Sides => (SIDES.map(|q| line([q * x, -0.5], [q * x, -(ln - 1.2)], false)).to_vec(), Some(ln - 0.22)),
        Rail::Finish => (vec![u(-3.2, -3.2, -(ln - 0.14), false)], Some(2.2)),
    }
}
/// What the wheel can bump into: every railing post and lantern post.
pub fn posts(surfaces: &[Surface]) -> Vec<Pole> {
    let mut out = vec![];
    for s in surfaces {
        let Kind::Box { length, heading, top } = s.kind else { continue }; let (sn, cs) = heading.sin_cos(); let (rails, lamp) = railing(s);
        let mut put = |p: [f64; 2], r: f64, h: f64| { let along = -p[1] - length / 2.0; out.push(Pole { pos: [s.x + sn * along + cs * p[0], top + h / 2.0, s.z - cs * along + sn * p[0]], r, h, barrel: false }) };
        for p in rails.concat() { put(p, 0.082, 0.98) }
        if let Some(z) = lamp { for q in SIDES { put([q * (s.width / 2.0 - 0.1), -z], 0.102, 1.75) } }
    }
    out
}

/// The ropes between railing posts, as low walls that keep the wheel on its deck.
pub fn ropes(surfaces: &[Surface]) -> Vec<Block> {
    let mut out = vec![];
    for s in surfaces {
        let Kind::Box { length, heading, top } = s.kind else { continue }; let (sn, cs) = heading.sin_cos(); let at = |p: &[f64; 2]| { let along = -p[1] - length / 2.0; [s.x + sn * along + cs * p[0], s.z - cs * along + sn * p[0]] };
        for run in railing(s).0 { for w in run.windows(2) { let ([ax, az], [bx, bz]) = (at(&w[0]), at(&w[1])); let (x, z, h) = ((ax + bx) / 2.0, (az + bz) / 2.0, (bx - ax).atan2(az - bz));
            out.push(Block { x, z, heading: h, along: (bx - ax).hypot(bz - az) / 2.0, across: 0.03, base: top, rise: 0.0, h: 0.76, wall: ((s.x - x) * h.cos() + (s.z - z) * h.sin()).signum() }) } }
    }
    out
}

pub fn build(level: &Level) -> Decks {
    let mut out = Decks { chunks: vec![], lanterns: vec![] };
    for (ci, s) in level.surfaces.iter().enumerate() {
        let mut d = Builder { r: Rng::new(1000 + ci as u32 * 77), g: std::array::from_fn(|_| Geo::new()), look: level.look };
        // deck frame: origin at the middle of the near edge on top, -Z along travel, +X right
        let (arc, ramp) = (matches!(s.kind, Kind::Arc { .. }), matches!(s.kind, Kind::Ramp { .. })); let w = s.width;
        let (m, ln, bend) = match s.kind {
            Kind::Arc { radius, h0, turn, top, .. } => { let sg = turn.signum(); (place(s.x - h0.cos() * sg * radius, top, s.z - h0.sin() * sg * radius, -h0, 0.0, 0.0), turn.abs() * radius, Some((sg, radius))) }
            Kind::Box { length, heading: h, top } => (place(s.x - h.sin() * length / 2.0, top, s.z + h.cos() * length / 2.0, -h, 0.0, 0.0), length, None),
            Kind::Ramp { length, heading: h, y0, y1 } => (place(s.x - h.sin() * length / 2.0, y0, s.z + h.cos() * length / 2.0, -h, (y1 - y0).atan2(length), 0.0), length.hypot(y1 - y0), None),
        };
        let climb = if let Kind::Arc { rise, .. } = s.kind { rise / ln } else { 0.0 }; for g in &mut d.g { g.m = m; g.bend = bend; g.climb = climb }
        let trim_w = (w * 0.09).min(0.17); let metal = s.mat == Mat::Metal; let seg = arc.then_some(26); let beam = if w > 2.5 { 0.56 } else { 0.34 }; let lane = arc || ramp || w < 2.5; let side = Board { seg, ..Default::default() };
        // --- thick side beams with a white stripe, and a white edge trim flush with the top
        if !matches!(s.style, Style::Girder | Style::Plank | Style::Block | Style::Slick) {
            for q in SIDES {
                d.strip(metal, q * (w / 2.0 - trim_w / 2.0), 0.0, 0.0, ln, trim_w, 0.09, side);
                if metal { // rolled channel, open side inward
                    let (a, h) = (0.1, beam - 0.1); let mut c = [[q * 0.05, 0.0, 1.0], [q * 0.05, -h, 1.0], [-q * a, -h, 0.6], [-q * a, -h + 0.05, 0.5], [0.0, -h + 0.05, 0.5], [0.0, -0.05, 0.5], [-q * a, -0.05, 0.5], [-q * a, 0.0, 0.6]]; if q > 0.0 { c.reverse() }
                    let g = d.put(Skin::Steel, q * (w / 2.0 - 0.05), -0.1, 0.0, 0.0, 0.0); g.tint = DARK; g.prism(&c, ln, seg.unwrap_or(1), 0.012, 0.3);
                } else { let tint = Some(d.worn_brown()); d.board(Skin::Wood, q * (w / 2.0 - 0.1), -0.095, 0.0, ln, 0.18, beam - 0.1, Board { tint, bottom: true, chamfer: Some(0.02), ..side }) }
                let sl = ln - if arc { 0.0 } else { 0.7 };
                if sl > 0.5 { d.strip(metal, q * (w / 2.0 + 0.004), -0.095 - (beam - 0.1) * 0.38, if arc { 0.0 } else { -0.35 }, sl, 0.17, 0.03, Board { rz: -q * FRAC_PI_2, chamfer: Some(0.008), ..side }) }
            }
            if !lane { for (z, q) in [(0.0, 1.0), (-ln, -1.0)] {
                let across = Board { ry: -FRAC_PI_2, ..Default::default() }; let wi = w - 2.0 * trim_w - 0.01;
                d.strip(metal, -wi / 2.0, 0.0, z - q * trim_w / 2.0, wi, trim_w, 0.09, across);
                if metal { let g = d.put(Skin::Steel, -w / 2.0 + 0.06, -0.1, z - q * 0.05, -FRAC_PI_2, 0.0); g.tint = DARK; g.plate(0.1, w - 0.12, beam - 0.1, Plate { bottom: true, us: 0.3, ..Default::default() }) }
                else { let tint = Some(d.worn_brown()); d.board(Skin::Wood, -w / 2.0 + 0.19, -0.095, z - q * 0.1, w - 0.38, 0.18, beam - 0.1, Board { tint, bottom: true, chamfer: Some(0.02), ..across }) }
                d.strip(metal, -w / 2.0 + 0.35, -0.095 - (beam - 0.1) * 0.38, z + q * 0.004, w - 0.7, 0.17, 0.03, Board { rz: -q * FRAC_PI_2, chamfer: Some(0.008), ..across });
            } }
        }
        let iw = w - 2.0 * trim_w - 0.02; let il = if lane { ln } else { ln - 2.0 * trim_w - 0.02 }; let iz = if lane { 0.0 } else { -(trim_w + 0.01) };
        // --- walking surface
        if s.style == Style::Cracked { // loose, greyed boards laid across, none quite straight
            let n = round(ln / 0.42).max(2.0) as usize; let p = ln / n as f64;
            for k in 0..n { let (y, rz, turn) = (-d.r.next() * 0.03, (d.r.next() - 0.5) * 0.03, (d.r.next() - 0.5) * 0.09); let b = 0.42 + d.r.next() * 0.16; let short = d.r.next() * 0.3; d.board(Skin::Wood, -w / 2.0 + 0.05 + short / 2.0, y, -(k as f64 + 0.5) * p, w - 0.1 - short, p - 0.05, 0.08, Board { ry: -FRAC_PI_2 + turn, rz, tint: Some([b, b * 0.95, b * 0.88]), bottom: true, chamfer: Some(0.02), ..Default::default() }) }
            for q in SIDES { d.board(Skin::Wood, q * (w / 2.0 - 0.3), -0.10, 0.0, ln, 0.14, 0.14, Board { tint: Some(times(BROWN, 0.8)), bottom: true, ..Default::default() }) }
        } else if s.style == Style::Pad { // a sprung yellow plate on a steel tray
            d.g[Skin::Paint as usize].aux = [0.0, 1.0]; let g = d.put(Skin::Paint, 0.0, 0.0, iz, 0.0, 0.0); g.tint = [0.98, 0.62, 0.07]; g.plate(iw, il, 0.05, Plate { bottom: true, chamfer: 0.02, nx: 2, nz: Some(2), ..Default::default() }); d.g[Skin::Paint as usize].aux = [0.0; 2];
            for x in SIDES { for k in 0..2 { let z = iz - il * (0.25 + 0.5 * k as f64); let coil: Vec<DVec3> = (0..=48).map(|i| { let t = i as f64 / 48.0; let (s, c) = (t * 4.0 * std::f64::consts::TAU).sin_cos(); DVec3::new(c * 0.16, -0.06 - t * 0.42, s * 0.16) }).collect(); let g = d.put(Skin::Steel, x * iw * 0.3, 0.0, z, 0.0, 0.0); g.tint = STEEL; g.tube(&coil, 0.028, Tube { sides: 7, u_len: 0.6, closed: false, up: Some(DVec3::Y) }) } }
            let g = d.put(Skin::Steel, 0.0, -0.48, iz, 0.0, 0.0); g.tint = DARK; g.plate(iw, il, 0.06, Plate { bottom: true, us: 0.3, ..Default::default() });
        } else if s.style == Style::Painted { // broad bands of colour, each a shade lighter or darker than the last
            let n = round(ln / 1.55).max(2.0) as usize; let l = il / n as f64; let c = d.look.floor; d.g[Skin::Paint as usize].aux = [0.0, 2.0]; for k in 0..n { let b = if k % 2 == 0 { 1.0 } else { 0.86 } + d.r.next() * 0.03; let uo = [d.r.next(), d.r.next()]; let g = d.put(Skin::Paint, 0.0, 0.0, iz - k as f64 * l, 0.0, 0.0); g.tint = times(c, b); g.plate(iw, l + 0.002, 0.10, Plate { chamfer: 0.004, bottom: true, nx: 4, nz: Some(2), us: 0.05, uo, ..Default::default() }) } d.g[Skin::Paint as usize].aux = [0.0; 2];
        } else if s.style == Style::Block { // all of it turns over; see gadgets
        } else if s.style == Style::Slick {
            if !arc { let g = d.put(Skin::Steel, 0.0, -0.17, -0.05, 0.0, 0.0); g.tint = DARK; g.plate(iw, ln - 0.1, 0.06, Plate { bottom: true, us: 0.3, ..Default::default() }) } // its flat sides would cut across a curve
        } else if s.style == Style::Belt { // the frame: a dark bed and a roller at each end
            let g = d.put(Skin::Steel, 0.0, -0.14, -0.05, 0.0, 0.0); g.tint = times(DARK, 0.6); g.plate(iw, ln - 0.1, 0.05, Plate { bottom: true, us: 0.3, ..Default::default() });
            for z in [-0.14, -ln + 0.14] { let g = d.put(Skin::Steel, 0.0, 0.0, 0.0, 0.0, 0.0); g.tint = STEEL; g.tube(&[-iw / 2.0, iw / 2.0].map(|x| DVec3::new(x, -0.12, z)), 0.10, Tube { sides: 16, u_len: 1.0, closed: false, up: None }) }
        } else if !metal {
            if arc { // planks laid across the curve
                let n = round(ln / 0.62) as usize; let p = ln / n as f64;
                for k in 0..n { let y = -d.r.next() * 0.008; d.board(Skin::Wood, -iw / 2.0, y, -(k as f64 + 0.5) * p, iw, p - 0.022, 0.1, Board { ry: -FRAC_PI_2, bottom: true, seg: Some(4), ..Default::default() }) }
                for k in 0..n { for q in SIDES { for e in [-0.16, 0.16] { d.nail(q * (iw / 2.0 - 0.13), -(k as f64 + 0.5) * p + e, -0.003) } } }
            } else {
                let plank = s.style == Style::Plank; let nr = if plank { 2 } else { round(iw / 0.98).max(3.0) as usize };
                let ws: Vec<f64> = (0..nr).map(|_| if plank { 1.0 } else { 0.88 + d.r.next() * 0.24 }).collect(); let sum: f64 = ws.iter().sum();
                let w0 = if plank { w } else { iw }; let mut x = -w0 / 2.0; let mut joints = vec![]; let mut z = 0.22; while z < il - 0.1 { joints.push(z); z += 2.3 } joints.push(il - 0.2);
                for wk in ws {
                    let wd = wk / sum * w0; let (mut z, mut left, mut first) = (0.0, il, true);
                    while left > 0.01 {
                        let mut len = if plank { left } else if first { 1.8 + d.r.next() * 3.4 } else { 3.4 + d.r.next() * 3.2 }; if left - len < 1.3 { len = left } first = false;
                        let y = -0.001 - d.r.next() * 0.009; let rz = (d.r.next() - 0.5) * 0.006;
                        d.board(Skin::Wood, x + wd / 2.0, y, iz - z - 0.004, len - 0.012, wd - 0.02, 0.13, Board { bottom: true, rz, chamfer: Some(0.016), ..Default::default() });
                        let mut ns = vec![0.13, len - 0.14]; ns.extend(joints.iter().filter(|&&j| j > z + 0.7 && j < z + len - 0.7).map(|j| j - z));
                        for q in ns { for e in [-0.3, 0.3] { let nx = x + wd / 2.0 + e * wd + (d.r.next() - 0.5) * 0.03; let nz = iz - z - q + (d.r.next() - 0.5) * 0.03; d.nail(nx, nz, -0.004) } }
                        z += len; left -= len;
                    }
                    x += wd;
                }
                if plank {
                    for z in [-0.1, -ln + 0.1] { d.strip(false, -w / 2.0 - 0.02, 0.004, z, w + 0.04, 0.2, 0.03, Board { ry: -FRAC_PI_2, ..Default::default() }) }
                    for q in SIDES { d.board(Skin::Wood, q * (w / 2.0 - 0.12), -0.13, 0.0, ln, 0.16, 0.2, Board { tint: Some(BROWN), bottom: true, ..Default::default() }); d.strip(false, q * (w / 2.0 - 0.012), -0.03, -0.01, ln - 0.02, 0.05, 0.09, Board::default()) }
                }
            }
            let g = d.put(Skin::Wood, 0.0, -0.115, -0.05, 0.0, 0.0); g.tint = [0.05, 0.035, 0.025]; // dark lining under the gaps
            g.plate(iw - 0.04, ln - 0.1, 0.01, Plate { nx: 1, nz: Some(if arc { 26 } else { 1 }), us: 0.05, sides: false, ..Default::default() });
            if !lane { let mut z = 1.1; while z < ln - 0.5 { d.board(Skin::Wood, -w / 2.0 + 0.2, -0.135, -z, w - 0.4, 0.2, 0.3, Board { ry: -FRAC_PI_2, tint: Some(times(BROWN, 0.8)), bottom: true, seg: Some(2), ..Default::default() }); z += 1.5 } }
        } else {
            match s.style {
                Style::Plates { across, along, chequered } => d.plates(iw, il, iz, across, along, chequered, true, 0.02),
                Style::HalfGrate => { d.plates(iw, il * 0.5, iz, 2, 1, true, true, 0.02); d.grate(iw, il * 0.5, iz - il * 0.5, false) }
                Style::Girder => girder(&mut d, w, ln),
                _ => d.grate(iw, ln, 0.0, true),
            }
            let ribs = |d: &mut Builder, from: f64, to: f64, step: f64, t: f64, nz: usize| { let mut z = from; while z < to {
                let g = d.put(Skin::Steel, -w / 2.0 + 0.1, -0.1, -z, -FRAC_PI_2, 0.0); g.tint = times(STEEL, 0.8); g.plate(0.12, w - 0.2, t, Plate { us: 0.3, bottom: true, nx: 1, nz: Some(nz), ..Default::default() }); z += step } };
            if !lane { d.g[Skin::Steel as usize].aux = [0.0; 2]; ribs(&mut d, 0.9, ln - 0.4, 1.1, 0.28, 2) }
            if ramp { ribs(&mut d, 0.5, ln, 1.0, 0.2, 1) }
        }
        // --- rope-and-post railings and lantern posts, kept to the edges
        let (rails, lamp_z) = railing(s); for r in &rails { d.rail(r) } let x = w / 2.0 - 0.1;
        if let Some(z) = lamp_z { for q in SIDES { if let Some(l) = d.post(q * x, -z, 1.75, true) { out.lanterns.push(m * l) } } }
        for (mut geo, skin) in d.g.into_iter().zip([Skin::Wood, Skin::Paint, Skin::Steel, Skin::Rope]) { if !geo.idx.is_empty() { geo.fix_winding(); out.chunks.push(Chunk { deck: s.id, surface: ci, skin, geo }) } }
    }
    out
}

/// The riveted I-beam under the swinging logs.
fn girder(d: &mut Builder, w: f64, ln: f64) {
    let steel = Skin::Steel; d.plates(w, ln, 0.0, 1, 5, false, false, 0.012);
    for q in SIDES {
        d.g[steel as usize].aux = [0.0; 2];
        let mut z = 0.16; while z < ln { d.rivet(q * (w / 2.0 - 0.26), 0.0, -z, Ax::Y, 0.036); d.rivet(q * (w / 2.0 - 0.42), 0.0, -z, Ax::Y, 0.036); z += 0.3 }
        d.strip(true, q * (w / 2.0 - 0.075), 0.005, 0.0, ln, 0.15, 0.02, Board::default());
        let g = d.put(steel, q * 0.5, -0.09, 0.0, 0.0, 0.0); g.tint = DARK; g.plate(0.07, ln, 1.15, Plate { us: 0.3, nx: 1, nz: Some(14), ..Default::default() });
        for (y, e) in [(-0.09, 1.0), (-1.24, -1.0)] {
            let mut c = [[0.0, 0.0, 1.0], [q * 0.28, 0.0, 1.0], [q * 0.28, -e * 0.045, 1.0], [q * 0.045, -e * 0.045, 1.0], [q * 0.045, -e * 0.28, 1.0], [0.0, -e * 0.28, 1.0]]; if q * e > 0.0 { c.reverse() }
            d.put(steel, q * 0.535, y, 0.0, 0.0, 0.0).prism(&c, ln, 1, 0.008, 0.3);
            let mut z = 0.2; while z < ln { d.rivet(q * 0.58, y - e * 0.18, -z, if q > 0.0 { Ax::X } else { Ax::NegX }, 0.036); z += 0.3 }
        }
        let mut z = 0.9; while z < ln { d.put(steel, q * 0.66, -0.13, -z, 0.0, 0.0).plate(0.24, 0.05, 1.07, Plate { us: 0.3, nx: 1, nz: Some(1), bottom: true, ..Default::default() }); z += 1.75 }
    }
    d.put(steel, 0.0, -1.24, 0.0, 0.0, 0.0).plate(w * 0.9, ln, 0.08, Plate { us: 0.3, bottom: true, nz: Some(14), ..Default::default() });
    for z in [0.0, ln - 0.06] { d.put(steel, 0.0, -0.09, -z, 0.0, 0.0).plate(1.05, 0.06, 1.15, Plate { us: 0.3, ..Default::default() }) }
   
}
