//! Every screen as vector art, drawn at the window's true resolution. Measurements come from the web game's style.css and ui.js.
//! All positions are in logical pixels; a `Sprite` says where its picture goes.
use resvg::{tiny_skia, usvg}; use std::{f64::consts::PI, fmt::Write, sync::Arc};
const NAVY: &str = "#12263f"; const CLOUD: &str = "#fdfcf8"; const GOLD: &str = "#ffd66b"; const SHADE: &str = "rgb(9,26,48)"; const WASH: &str = "rgb(16,62,116)";

/// Straight-alpha sRGB pixels.
pub struct Sprite { pub x: f64, pub y: f64, pub w: f64, pub h: f64, pub px: [u32; 2], pub rgba: Vec<u8> }
#[derive(Clone, Copy, Debug, PartialEq)] pub struct Rect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
impl Rect { pub fn contains(&self, x: f64, y: f64) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h } }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub enum Touch { #[default] Idle, Hover, Down }
#[derive(Clone, Copy, PartialEq)] enum Font { Sign, Text(u16) }
/// Offset x, offset y, blur radius, colour, opacity.
type Shadow = (f64, f64, f64, &'static str, f64);

pub struct Ui { fonts: [Arc<Vec<u8>>; 3] }
/// Hands the three bundled fonts to the vector renderer.
impl usvg::FontResolver for Ui {
    fn select_font(&self, f: &usvg::Font) -> Option<usvg::FontKey> { Some(usvg::FontKey(if f.families().iter().any(|f| matches!(f, usvg::FontFamily::Named(n) if n == "Signika")) { if f.weight() >= 600 { 2 } else { 1 } } else { 0 })) }
    fn select_fallback(&self, _: char, _: &usvg::Font, _: &[usvg::FontKey]) -> Option<usvg::FontKey> { None }
    fn load(&self, k: usvg::FontKey) -> Option<usvg::FontData> { struct Shared(Arc<Vec<u8>>); impl AsRef<[u8]> for Shared { fn as_ref(&self) -> &[u8] { &self.0 } } Some(usvg::FontData::new(Shared(self.fonts[k.0 as usize].clone()), 0)) }
}
pub fn time(s: f64) -> String { let t = (s.max(0.0) * 10.0 + 1e-6).floor() as u64; format!("{}:{:02}.{}", t / 600, t % 600 / 10, t % 10) }
/// To the thousandth, for leaderboards.
pub fn exact(ms: u32) -> String { format!("{}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000) }
fn n(v: f64) -> String { format!("{v:.3}") }

/// Window size and the measurements that follow from it.
#[derive(Clone, Copy, Debug, PartialEq)] pub struct View { pub w: f64, pub h: f64, pub scale: f64 }
impl View {
    fn vw(self, k: f64, lo: f64, hi: f64) -> f64 { (self.w * k / 100.0).clamp(lo, hi) } fn vh(self, k: f64, lo: f64, hi: f64) -> f64 { (self.h * k / 100.0).clamp(lo, hi) }
    fn left(self) -> f64 { 16.0 + self.vw(4.2, 6.0, 84.0) } fn big(self) -> bool { self.w >= 1500.0 && self.h >= 800.0 }
    fn name(self) -> f64 { self.vw(7.7, 56.0, 132.0) } fn goal(self) -> f64 { self.vw(1.7, 19.0, 29.0) }
    fn title_top(self) -> f64 { let ready = self.button_h() + if self.big() { 64.0 } else { 52.0 }; (self.h - (1.87 * self.name() + 3.65 * self.goal() + self.vh(3.4, 18.0, 40.0) + ready)) / 2.0 }
    fn foot(self) -> f64 { self.title_top() + 1.87 * self.name() + 3.65 * self.goal() + self.vh(3.4, 18.0, 40.0) }
    fn button_h(self) -> f64 { if self.big() { 92.0 } else { 78.0 } }
    fn whole(self, r: Rect) -> Rect { let s = |k: f64| (k * self.scale).round() / self.scale; Rect { x: s(r.x), y: s(r.y), w: s(r.w), h: s(r.h) } }
    pub fn play(self) -> Rect { self.whole(Rect { x: self.left(), y: self.foot(), w: if self.big() { 280.0 } else { 232.0 }, h: self.button_h() }) }
    /// Opens the map screen: beside Play on the title, beside the card after a win.
    pub fn maps(self, won: bool) -> Rect { let p = if won { let (c, a) = (self.card(), self.again()); Rect { x: c.x, w: c.w, ..a } } else { self.play() }; Rect { x: p.x + p.w + 22.0, y: p.y, w: if self.big() { 224.0 } else { 186.0 }, h: p.h } }
    /// Top of a menu screen, height of its heading, and the height and spacing of its blocks.
    fn menu(self, rows: f64) -> (f64, f64, f64, f64) { let f = self.vw(4.4, 40.0, 70.0); let head = f * 1.1 + self.vh(2.6, 8.0, 26.0); let row = self.vh(10.0, 56.0, 84.0); let gap = self.vh(1.6, 6.0, 16.0); (((self.h - (head + row * rows + gap * (rows - 1.0))) / 2.0).max(0.0), head, row, gap) }
    /// Part of a menu row: `from` and `to` run from 0 to 1 across it.
    fn cell(self, rows: f64, i: f64, w: f64, from: f64, to: f64) -> Rect { let (top, head, row, gap) = self.menu(rows); let g = gap + 6.0; let x = from * (w + g); self.whole(Rect { x: self.left() + x, y: top + head + i * (row + gap), w: to * (w + g) - g - x, h: row }) }
    pub fn menu_item(self, i: usize) -> Rect { let w = (self.menu(5.0).2 * 5.9).clamp(330.0, 480.0); self.cell(5.0, i as f64, w, 0.0, 1.0) }
    /// The stock maps: 20 cards in rows of five, then the Random map, Back and Online buttons beside the heading.
    pub fn stock(self, i: usize) -> Rect {
        let f = self.vw(4.4, 40.0, 70.0); let head = (f * 1.1).max(56.0) + self.vh(2.6, 8.0, 26.0); let gap = self.vh(2.4, 9.0, 22.0); let left = self.left().min(self.w * 0.05); let w = (self.w - left * 2.0 - gap * 4.0) / 5.0;
        let h = ((self.h - head - gap * 3.0 - self.vh(9.0, 30.0, 110.0)) / 4.0).min(w * 0.72); let top = (self.h - head - h * 4.0 - gap * 3.0) / 2.0;
        let end = left + w * 5.0 + gap * 4.0; let bh = self.vh(8.6, 48.0, 72.0); let (random, back, online) = if self.w < 1100.0 { (bh * 3.1, bh * 2.4, bh * 2.8) } else { (bh * 4.3, bh * 2.7, bh * 3.1) }; let side = gap + 6.0;
        self.whole(match i { 20 => Rect { x: end - back - gap - 6.0 - random, y: top, w: random, h: bh }, 21 => Rect { x: end - back, y: top, w: back, h: bh }, 22 => Rect { x: end - back - random - online - side * 2.0, y: top, w: online, h: bh }, _ => Rect { x: left + (i % 5) as f64 * (w + gap), y: top + head + (i / 5) as f64 * (h + gap), w, h } })
    }
    /// The small ranking button in the corner of a stock map, wider when it shows a place.
    pub fn rank(self, i: usize, place: Option<u32>) -> Rect { let r = self.stock(i); let h = (r.h * 0.22).max(24.0); let w = h * if place.is_some() { 2.25 } else { 1.3 }; Rect { x: r.x + r.w - w - r.h * 0.06, y: r.y + r.h * 0.045, w, h } }
    /// The random map screen: three difficulties, the seed box, Roll, Ride and Back.
    pub fn pick(self, i: usize) -> Rect { let w = (self.menu(4.0).2 * 6.8).clamp(400.0, 560.0); let c = |row, a, b| self.cell(4.0, row, w, a, b); match i { 0..3 => c(0.0, i as f64 / 3.0, (i + 1) as f64 / 3.0), 3 => c(1.0, 0.0, 0.62), 4 => c(1.0, 0.62, 1.0), 5 => c(2.0, 0.0, 1.0), _ => c(3.0, 0.0, 1.0) } }
    fn card(self) -> Rect { let (w, h) = if self.big() { (420.0, 489.2) } else { (344.0, 412.75) }; self.whole(Rect { x: self.left(), y: (self.h - h) / 2.0, w, h }) }
    pub fn again(self) -> Rect { let c = self.card(); let (side, below) = if self.big() { (36.0, 42.0) } else { (28.0, 32.0) }; let h = self.button_h(); Rect { x: c.x + side, y: c.y + c.h - below - h, w: c.w - side * 2.0, h } }
    /// The settings screen: three page tabs (0 to 2), seven rows (3 to 9), Back (10) and Reset (11).
    pub fn setting(self, i: usize) -> Rect {
        let f = self.vw(4.4, 40.0, 70.0); let head = f * 1.1 + self.vh(1.8, 6.0, 20.0); let (row, gap) = (self.vh(6.6, 31.0, 60.0), self.vh(1.4, 4.0, 13.0)); let w = (row * 12.0).clamp(420.0, 700.0).min(self.w - self.left() * 2.0); let top = ((self.h - head - row * 9.0 - gap * 8.0) / 2.0 - 8.0).max(2.0) + head;
        let cell = |line: usize, a: f64, b: f64| { let g = gap + 6.0; let x = a * (w + g); Rect { x: self.left() + x, y: top + line as f64 * (row + gap), w: b * (w + g) - g - x, h: row } };
        self.whole(match i { 0..=2 => cell(0, i as f64 / 3.0, (i + 1) as f64 / 3.0), 3..=9 => cell(i - 2, 0.0, 1.0), 10 => cell(8, 0.0, 0.5), _ => cell(8, 0.5, 1.0) })
    }
    /// The part of a settings row that a slider fills.
    pub fn slider(self, i: usize) -> Rect { let r = self.setting(i); Rect { x: r.x + r.w * 0.48, y: r.y, w: r.w * 0.36, h: r.h } }
    /// Opens the settings; beside the corner button.
    pub fn gear(self) -> Rect { let c = self.corner(); Rect { x: c.x - 74.0, ..c } }
    /// The button for a new version, next to the other buttons.
    pub fn news(self) -> Rect { let w = if self.big() { 340.0 } else { 280.0 }; let g = self.gear(); Rect { x: g.x - w - 16.0, w, ..g } }
    /// The profile: the player's name, above the name of the game.
    pub fn person(self) -> Rect { let (w, h) = if self.big() { (320.0, 66.0) } else if self.title_top() < 100.0 { (224.0, 46.0) } else { (270.0, 58.0) }; Rect { x: self.left(), y: if h < 50.0 { 12.0 } else { 16.0 }, w, h } }
    /// The skins button, beside the account.
    pub fn wheel(self) -> Rect { let p = self.person(); Rect { x: p.x + p.w + 16.0, w: if self.big() { 210.0 } else { 140.0 }, ..p } }
    /// The skins page: two columns of cards on the left, the last one is Back.
    pub fn skin(self, i: usize) -> Rect {
        let f = self.vw(4.4, 40.0, 70.0); let head = f * 1.1 + self.vh(2.6, 8.0, 26.0); let gap = self.vh(2.4, 9.0, 22.0); let left = self.left().min(self.w * 0.05); let h = ((self.h - head - gap * 3.0 - self.vh(9.0, 30.0, 110.0)) / 4.0).min(190.0); let w = ((self.w * 0.48 - left - gap) / 2.0).min(h * 1.75); let top = (self.h - head - h * 4.0 - gap * 3.0) / 2.0;
        self.whole(Rect { x: left + (i % 2) as f64 * (w + gap), y: top + head + (i / 2) as f64 * (h + gap), w, h })
    }
    pub fn corner(self) -> Rect { Rect { x: self.w - 76.0, y: 16.0, w: 60.0, h: 62.0 } }
}

impl Ui {
    /// The two typefaces: the sign lettering, and the text face at weights 500 and 600.
    pub fn new(sign: Vec<u8>, text500: Vec<u8>, text600: Vec<u8>) -> Self {
        Ui { fonts: [sign, text500, text600].map(Arc::new) }
    }
    fn face(&self, f: Font) -> ttf_parser::Face<'_> { ttf_parser::Face::parse(&self.fonts[match f { Font::Sign => 0, Font::Text(600) => 2, Font::Text(_) => 1 }], 0).expect("bundled font is valid") }
    fn width(&self, f: Font, size: f64, s: &str) -> f64 { let face = self.face(f); s.chars().filter_map(|c| face.glyph_index(c)).filter_map(|g| face.glyph_hor_advance(g)).map(f64::from).sum::<f64>() * size / face.units_per_em() as f64 }
    /// Baseline of a line of text whose line box starts at `top`.
    fn base(&self, f: Font, size: f64, top: f64, line: f64) -> f64 { let c = self.face(f); let k = size / c.units_per_em() as f64; let (a, d) = (c.ascender() as f64 * k, -c.descender() as f64 * k); top + (line - a - d) / 2.0 + a }
    fn text(&self, f: Font, size: f64, x: f64, y: f64, fill: &str, extra: &str, s: &str, shadows: &[Shadow]) -> String {
        if s.is_empty() { return String::new() } let s = &s.replace('&', "&amp;").replace('<', "&lt;"); // names come from other players
        let (family, weight) = match f { Font::Sign => ("Sansita One", 400), Font::Text(w) => ("Signika", w) }; let mut o = String::new(); let mut one = |x: f64, y: f64, fill: &str, more: &str| { let bold = if matches!(f, Font::Text(_)) && size < 40.0 && fill != NAVY { format!(r#"stroke="{fill}" stroke-width="{}""#, n(size * 0.022)) } else { String::new() }; // browsers draw small light text a little heavier
        let _ = write!(o, r#"<text x="{}" y="{}" {bold} font-family="{family}" font-weight="{weight}" font-size="{}" fill="{fill}" {extra} {more}>{s}</text>"#, n(x), n(y), n(size)); };
        for (dx, dy, blur, color, a) in shadows.iter().rev() { one(x + dx, y + dy, color, &format!(r#"fill-opacity="{a}" {}"#, soft(*blur))) } one(x, y, fill, ""); o
    }
    fn draw(&self, v: View, r: Rect, body: &str) -> Sprite {
        let snap = |k: f64| (k * v.scale).floor() / v.scale; let r = Rect { x: snap(r.x), y: snap(r.y), ..r }; // whole screen pixels stay sharp
        let px = [(r.w * v.scale).ceil().max(1.0) as u32, (r.h * v.scale).ceil().max(1.0) as u32]; let mut blurs = String::new(); for (i, _) in body.match_indices("url(#b") { let id: String = body[i + 6..].chars().take_while(|c| *c != ')').collect(); let mark = format!(r#"id="b{id}""#); if !blurs.contains(&mark) { let _ = write!(blurs, r#"<filter {mark} x="-1" y="-1" width="3" height="3" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="{}"/></filter>"#, id.parse::<f64>().unwrap_or(0.0) / 200.0); } }
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{0}" height="{1}" viewBox="{2} {3} {4} {5}"><defs>{DEFS}{blurs}</defs>{body}</svg>"#, px[0], px[1], n(r.x), n(r.y), n(px[0] as f64 / v.scale), n(px[1] as f64 / v.scale));
        let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers { font: self, ..Default::default() }).unwrap_or_else(|e| panic!("bad screen art: {e}\n{svg}")); let mut map = tiny_skia::Pixmap::new(px[0], px[1]).expect("sprite has a size"); resvg::render(&tree, tiny_skia::Transform::default(), &mut map.as_mut());
        Sprite { x: r.x, y: r.y, w: px[0] as f64 / v.scale, h: px[1] as f64 / v.scale, px, rgba: map.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect() }
    }

    // ---------------------------------------------------------------- title and loading
    fn sign(&self, v: View) -> String {
        let (x, top, f) = (v.left(), v.title_top(), v.name()); let mut sh: Vec<Shadow> = [0.012, 0.024, 0.036, 0.048, 0.06, 0.072].map(|k| (k * f, k * f, 0.0, NAVY, 1.0)).to_vec(); sh.push((0.09 * f, 0.12 * f, 0.16 * f, SHADE, 0.45)); let line = 0.86 * f; let ls = r#"letter-spacing="-0.005em""#; let wide = self.width(Font::Sign, f, "Cheese").max(self.width(Font::Sign, f, "Wheelie")) - 0.035 * f; let y2 = top + 1.01 * f;
        let g = v.goal(); let goal_top = top + 1.87 * f + 1.05 * g; let gs = [(0.0, 1.0, 2.0, SHADE, 0.75), (0.0, 1.0, 12.0, SHADE, 0.6)]; let mut o = self.text(Font::Sign, f, x, self.base(Font::Sign, f, top, line), CLOUD, ls, "Cheese", &sh);
        let _ = write!(o, r#"<g transform="rotate(-4.5 {} {})">{}</g>"#, n(x + 0.04 * wide), n(y2 + 0.82 * line), self.text(Font::Sign, f, x, self.base(Font::Sign, f, y2, line), GOLD, ls, "Wheelie", &sh));
        for (i, s) in ["Stay on the cheese.", "Don’t look down."].into_iter().enumerate() { o += &self.text(Font::Text(500), g, x, self.base(Font::Text(500), g, goal_top + i as f64 * 1.3 * g, 1.3 * g), CLOUD, "", s, &gs) } o
    }
    fn all(v: View) -> Rect { Rect { x: 0.0, y: 0.0, w: v.w, h: v.h } }
    /// Everything on the title screen except its button.
    /// `keys`: what is printed on the keys for lean left and right, roll, brake, hop and boost.
    pub fn title(&self, v: View, map: &str, best: Option<f64>, keys: &[String; 6]) -> Sprite {
        let mut o = format!(r#"<rect width="{}" height="{}" fill="url(#wash)"/>{}"#, v.w, v.h, self.sign(v)); let (b, m, big) = (v.play(), v.maps(false), v.big()); let t = Font::Text(500);
        let f = if big { 23.0 } else { 19.0 }; let lines: Vec<String> = [Some(map.to_string()), best.map(|s| format!("Best {}", time(s)))].into_iter().flatten().collect(); let lh = 1.3 * f; let top = b.y + (b.h - lh * lines.len() as f64) / 2.0;
        for (i, s) in lines.iter().enumerate() { o += &self.text(t, f, m.x + m.w + 22.0, self.base(t, f, top + i as f64 * lh, lh), CLOUD, "", s, &[(0.0, 1.0, 2.0, SHADE, 0.8), (0.0, 0.0, 10.0, SHADE, 0.6)]) }
        let (f, key, gap) = if big { (20.0, 37.0, 26.0) } else { (16.0, 30.0, 20.0) }; let y = b.y + b.h + gap; let mut x = b.x; let sh = [(0.0, 1.0, 2.0, SHADE, 0.8), (0.0, 0.0, 10.0, SHADE, 0.7)];
        for (keys, label) in [(&keys[..2], "lean"), (&keys[2..3], "roll"), (&keys[3..4], "brake"), (&keys[4..5], "hop"), (&keys[5..6], "boost")] {
            if keys[0].is_empty() { continue } // no key does this
            for (i, k) in keys.iter().enumerate() { if i > 0 { x += 1.0 } let tw = self.width(t, f, k); let w = (tw + 14.0).max(key); let _ = write!(o, r##"<rect x="{0}" y="{1}" width="{2}" height="{3}" rx="8" fill="{NAVY}"/><rect x="{4}" y="{5}" width="{6}" height="{key}" rx="6" fill="#a9bdd3"/><rect x="{4}" y="{5}" width="{6}" height="{7}" rx="6" fill="{CLOUD}"/>"##, n(x - 2.0), n(y - 2.0), n(w + 4.0), n(key + 4.0), n(x), n(y), n(w), n(key - 4.0)); o += &self.text(t, f, x + (w - tw) / 2.0, self.base(t, f, y, key - 4.0), NAVY, "", k, &[]); x += w + 7.0 }
            o += &self.text(t, f, x, self.base(t, f, y, key), CLOUD, "", label, &sh); x += self.width(t, f, label) + 16.0;
        } self.draw(v, Self::all(v), &o)
    }
    /// The painted sky behind the loading bar.
    pub fn veil(&self, v: View) -> Sprite {
        let (rx, ry) = (0.70 * v.w, 0.46 * v.h); let o = format!(r##"<defs><radialGradient id="glow" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate({} {}) scale({rx} {ry})"><stop offset="0" stop-color="#fff4de" stop-opacity=".75"/><stop offset="1" stop-color="#fff4de" stop-opacity="0"/></radialGradient></defs><rect width="{1}" height="{2}" fill="url(#sky)"/><rect width="{1}" height="{2}" fill="url(#glow)"/>{3}"##, 0.78 * v.w, v.w, v.h, self.sign(v)).replacen(&format!("translate({} {})", 0.78 * v.w, v.w), &format!("translate({} {})", 0.78 * v.w, 1.04 * v.h), 1); self.draw(v, Self::all(v), &o)
    }
    /// The cheese rolling along its plank.
    pub fn progress(&self, v: View, p: f64, label: &str) -> Sprite {
        let (x, y, t, p) = (v.left(), v.foot(), Font::Text(500), p.clamp(0.0, 1.0)); let roll = p * 288.0; let fill = ((roll + 21.0) / 330.0 * if p > 0.995 { 1.1 } else { 1.0 }).min(1.0) * 330.0; let pct = format!("{}%", (p * 100.0).round()); let base = self.base(t, 18.0, y + 66.0, 25.2); let sh = [(0.0, 1.0, 6.0, SHADE, 0.5)];
        let mut holes = String::new(); for a in 0..6 { let (s, c) = (a as f64 * PI / 3.0).sin_cos(); let _ = write!(holes, r#"<circle r="1.7" cx="{}" cy="{}"/>"#, n(8.6 * c), n(8.6 * s)); }
        let o = format!(r##"<rect x="{x}" y="{0}" width="330" height="9" rx="2" fill="{SHADE}" fill-opacity=".42"/><rect x="{x}" y="{0}" width="{1}" height="9" rx="2" fill="{CLOUD}"/><g transform="translate({2} {3}) rotate({4})"><circle r="20.5" fill="{NAVY}" fill-opacity=".3"/><circle r="19.4" fill="#f7bb35"/><circle r="15.6" fill="none" stroke="#c97f12" stroke-width="1.4"/><g fill="#b46d0c"><circle r="1.7"/>{holes}</g></g>"##, y + 45.0, n(fill), n(x + roll + 21.0), y + 24.0, n(roll / 21.0 * 57.3))
            + &self.text(t, 18.0, x, base, CLOUD, "", label, &sh) + &self.text(t, 18.0, x + 330.0, base, CLOUD, r#"text-anchor="end""#, &pct, &sh); self.draw(v, Rect { x: x - 12.0, y: y - 4.0, w: 354.0, h: 110.0 }, &o)
    }
    /// A chunky block with real thickness that sinks when pressed. `r` is its whole footprint; `value` sits at the right end.
    #[allow(clippy::too_many_arguments)]
    pub fn block(&self, v: View, r: Rect, look: Look, icon: Icon, label: &str, value: &str, t: Touch, focus: bool) -> Sprite {
        let depth = (r.h * 0.13).round(); let sink = match t { Touch::Down => depth - 2.0, Touch::Hover => -2.0, Touch::Idle => 0.0 }; let (x, y, w, h) = (r.x, r.y + sink, r.w, r.h - depth); let round = (h * 0.26).round(); let [light, face, low, side] = look.colours(); let over = if t == Touch::Hover { 0.16 } else { 0.0 };
        let bar = |x: f64, y: f64, w: f64, h: f64, rx: f64, fill: &str, a: f64, more: &str| format!(r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{fill}" fill-opacity="{a}" {more}/>"#, n(x), n(y), n(w), n(h), n(rx)); let foot = r.y + r.h; // the side fills the gap down to the ground
        let mut o = format!(r##"<defs><linearGradient id="face" x2="0" y2="1"><stop offset="0" stop-color="{light}"/><stop offset=".55" stop-color="{face}"/><stop offset="1" stop-color="{low}"/></linearGradient><clipPath id="in"><rect x="{}" y="{}" width="{}" height="{}" rx="{round}"/></clipPath></defs>"##, n(x), n(y), n(w), n(h));
        o += &bar(x - 1.0, r.y + 10.0, w + 2.0, r.h, round, SHADE, 0.45, &soft(18.0)); if focus || t == Touch::Hover { o += &bar(x - 7.0, y - 7.0, w + 14.0, foot - y + 14.0, round + 7.0, CLOUD, if focus { 1.0 } else { 0.35 }, "") }
        o += &(bar(x - 4.0, y - 4.0, w + 8.0, foot - y + 8.0, round + 4.0, NAVY, 1.0, "") + &bar(x, y, w, foot - y, round, side, 1.0, "") + &bar(x, y, w, h, round, "url(#face)", 1.0, ""));
        if look == Look::Cheese { o += r#"<g clip-path="url(#in)">"#; for (fx, fy, s) in [(0.045, 0.90, 0.17), (0.115, 0.13, 0.085), (0.93, 0.10, 0.15), (0.875, 0.80, 0.10), (0.985, 0.62, 0.12)] { let (cx, cy, s) = (x + fx * w, y + fy * h, s * h); let _ = write!(o, r##"<ellipse cx="{0}" cy="{1}" rx="{2}" ry="{3}" fill="#c97f12"/><ellipse cx="{0}" cy="{4}" rx="{5}" ry="{6}" fill="#e09a1f"/>"##, n(cx), n(cy), n(s * 1.12), n(s), n(cy + s * 0.22), n(s * 0.92), n(s * 0.74)); } o += "</g>" }
        let _ = write!(o, r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="none" stroke="white" stroke-opacity=".38" stroke-width="2"/><g clip-path="url(#in)">{}{}</g>"#, n(x + 2.5), n(y + 2.5), n(w - 5.0), n(h - 5.0), n(round - 2.5), bar(x + 6.0, y + 5.0, w - 12.0, h * 0.36, round * 0.7, "white", 0.20, ""), bar(x, y, w, h, 0.0, "white", over, ""));
        // icon and lettering, sized to the block and shrunk if a word would not fit
        let bare = icon == Icon::None; let mut f = h * if value.is_empty() { 0.50 } else { 0.40 }; let (art, gap) = if bare { (0.0, 0.0) } else if label.is_empty() { (h * 0.6, 0.0) } else { (h * 0.46, h * 0.17) }; let words = |f: f64| self.width(Font::Sign, f, label); let left = look != Look::Cheese && !bare; let room = w - if left { h * 0.30 + art + gap + h * 0.24 + if value.is_empty() { 0.0 } else { self.width(Font::Sign, f, value) + gap } } else { h * 0.7 + art + gap }; if words(f) > room { f *= room / words(f) }
        let ix = if left { x + h * 0.30 } else { x + (w - art - gap - words(f)) / 2.0 }; let cy = y + h / 2.0; let base = cy + 0.35 * f; let (ink, edge) = if look == Look::Cheese { (NAVY, "#ffe39a") } else { (CLOUD, NAVY) }; let out = format!(r#"stroke="{NAVY}" stroke-width="{}" stroke-linejoin="round" paint-order="stroke""#, n(f * 0.17));
        let _ = write!(o, r#"<g transform="translate({} {}) scale({})">{}</g><g transform="translate({} {}) scale({})">{}</g>"#, n(ix), n(cy - art / 2.0 + if left { 2.5 } else { 1.5 }), n(art / 24.0), icon.art(edge), n(ix), n(cy - art / 2.0), n(art / 24.0), icon.art(ink)); let tx = ix + art + gap;
        o += &if look != Look::Cheese { self.text(Font::Sign, f, tx, base + 2.0, NAVY, &out, label, &[]) + &self.text(Font::Sign, f, tx, base, ink, &out, label, &[]) } else { self.text(Font::Sign, f, tx, base, ink, "", label, &[(0.0, 1.5, 0.0, "#ffe39a", 1.0)]) };
        if !value.is_empty() { let vf = h * 0.36; o += &self.text(Font::Sign, vf, x + w - h * 0.24, cy + 0.35 * vf, GOLD, &format!(r#"text-anchor="end" stroke="{NAVY}" stroke-width="{}" stroke-linejoin="round" paint-order="stroke""#, n(vf * 0.17)), value, &[]) }
        self.draw(v, Rect { x: r.x - 22.0, y: r.y - 14.0, w: r.w + 44.0, h: r.h + 48.0 }, &o)
    }
    pub fn play(&self, v: View, t: Touch) -> Sprite { self.block(v, v.play(), Look::Cheese, Icon::Play, "Play", "", t, false) }
    pub fn again(&self, v: View, t: Touch) -> Sprite { self.block(v, v.again(), Look::Cheese, Icon::Again, "Ride again", "", t, false) }
    /// The square button in the corner.
    pub fn corner(&self, v: View, icon: Icon, t: Touch) -> Sprite { self.square(v, v.corner(), icon, t) }
    pub fn gear(&self, v: View, t: Touch) -> Sprite { self.square(v, v.gear(), Icon::Sliders, t) }
    pub fn news(&self, v: View, label: &str, t: Touch) -> Sprite { self.block(v, v.news(), Look::Cheese, Icon::Again, label, "", t, false) }
    pub fn wheel(&self, v: View, name: &str, t: Touch) -> Sprite { self.block(v, v.wheel(), Look::Cheese, Icon::Again, name, "", t, false) }
    /// The heading of the skins page. Only the left is dimmed, so that the wheel shows.
    pub fn skins(&self, v: View) -> Sprite { let a = v.skin(0); let f = v.vw(4.4, 40.0, 70.0); let sh = [0.02, 0.04, 0.06, 0.075].map(|k| (k * f, k * f, 0.0, NAVY, 1.0)); let to = v.skin(1); let edge = (to.x + to.w) / v.w; self.draw(v, Self::all(v), &(format!(r#"<defs><linearGradient id="side"><stop offset="0" stop-color="{WASH}" stop-opacity=".78"/><stop offset="{}" stop-color="{WASH}" stop-opacity=".62"/><stop offset="{}" stop-color="{WASH}" stop-opacity="0"/></linearGradient></defs><rect width="{}" height="{}" fill="url(#side)"/>"#, n(edge), n((edge + 0.12).min(1.0)), v.w, v.h) + &self.text(Font::Sign, f, a.x, self.base(Font::Sign, f, a.y - f * 1.1 - v.vh(2.6, 8.0, 26.0), f * 1.1), CLOUD, "", "Skins", &sh))) }
    /// One wheel: its picture (straight RGBA) with the name below. `on`: the wheel in use.
    #[allow(clippy::too_many_arguments)]
    pub fn skin(&self, v: View, i: usize, name: &str, picture: &[u8], size: [u32; 2], on: bool, t: Touch) -> Sprite {
        let r = v.skin(i); let depth = (r.h * 0.05).round().max(4.0); let sink = match t { Touch::Down => depth - 1.0, Touch::Hover => -2.0, Touch::Idle => 0.0 }; let (x, y, w, h) = (r.x, r.y + sink, r.w, r.h - depth); let foot = r.y + r.h; let round = (h * 0.12).round(); let [_, _, low, side] = if on { Look::Cheese } else { Look::Blue }.colours();
        let bar = |x: f64, y: f64, w: f64, h: f64, rx: f64, fill: &str, more: &str| format!(r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{fill}" {more}/>"#, n(x), n(y), n(w), n(h), n(rx)); let mut o = String::new(); if on || t == Touch::Hover { o += &bar(x - 6.0, y - 6.0, w + 12.0, foot - y + 12.0, round + 6.0, CLOUD, if on { "" } else { r#"fill-opacity=".5""# }) }
        o += &(bar(x - 3.0, y - 3.0, w + 6.0, foot - y + 6.0, round + 3.0, NAVY, "") + &bar(x, y, w, foot - y, round, side, "") + &bar(x, y, w, h, round, low, "")); let area = Rect { x: r.x - 9.0, y: r.y - 11.0, w: r.w + 18.0, h: r.h + 20.0 }; let mut s = self.draw(v, area, &o);
        // the picture fills the card and is cut to its corners
        let (sw, sh) = (size[0] as f64, size[1] as f64); let e = 2.5; let (px, py, pw, ph, pr) = (x + e, y + e, w - e * 2.0, h - e * 2.0, round - e); let zoom = (pw / sw).max(ph / sh); let texel = |u: i64, v: i64| { let i = ((v.clamp(0, sh as i64 - 1) * size[0] as i64 + u.clamp(0, sw as i64 - 1)) * 4) as usize; [picture[i] as f64, picture[i + 1] as f64, picture[i + 2] as f64] };
        for (k, c) in s.rgba.chunks_exact_mut(4).enumerate() {
            let (gx, gy) = (s.x + ((k as u32 % s.px[0]) as f64 + 0.5) / v.scale, s.y + ((k as u32 / s.px[0]) as f64 + 0.5) / v.scale); let (dx, dy) = ((gx - px - pw / 2.0).abs() - pw / 2.0 + pr, (gy - py - ph / 2.0).abs() - ph / 2.0 + pr); let a = (0.5 - (dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - pr) * v.scale).clamp(0.0, 1.0); if a == 0.0 { continue }
            let (u, w) = ((gx - px - pw / 2.0) / zoom + sw / 2.0 - 0.5, (gy - py - ph / 2.0) / zoom + sh / 2.0 - 0.5); let (fu, fw) = (u - u.floor(), w - w.floor()); let q = |a, b| texel(u.floor() as i64 + a, w.floor() as i64 + b); let (p00, p10, p01, p11) = (q(0, 0), q(1, 0), q(0, 1), q(1, 1)); let shade = 1.0 - 0.62 * ((gy - py) / ph - 0.62).clamp(0.0, 0.3) / 0.3;
            for j in 0..3 { let p = (p00[j] * (1.0 - fu) + p10[j] * fu) * (1.0 - fw) + (p01[j] * (1.0 - fu) + p11[j] * fu) * fw; c[j] = (c[j] as f64 * (1.0 - a) + (p * shade * if t == Touch::Hover { 1.08 } else { 1.0 }).min(255.0) * a) as u8 } c[3] = c[3].max((a * 255.0) as u8)
        }
        let f = h * 0.17; let out = format!(r#"stroke="{NAVY}" stroke-width="{}" stroke-linejoin="round" paint-order="stroke""#, n(f * 0.17)); let words = self.draw(v, area, &(self.text(Font::Sign, f, x + h * 0.09, y + h * 0.90, if on { GOLD } else { CLOUD }, &out, name, &[]) + &if on { self.text(Font::Text(600), h * 0.105, x + w - h * 0.09, y + h * 0.895, GOLD, r#"text-anchor="end""#, "In use", &[(0.0, 1.0, 1.0, SHADE, 0.7)]) } else { String::new() }));
        for (c, q) in s.rgba.chunks_exact_mut(4).zip(words.rgba.chunks_exact(4)) { let a = q[3] as f64 / 255.0; for j in 0..3 { c[j] = (c[j] as f64 * (1.0 - a) + q[j] as f64 * a) as u8 } c[3] = c[3].max(q[3]) } s
    }
    pub fn skin_back(&self, v: View, t: Touch) -> Sprite { let r = v.skin(7); let h = (r.h * 0.55).min(72.0); self.block(v, Rect { y: r.y + r.h - h, h, ..r }, Look::Red, Icon::Back, "Back", "", t, false) }
    pub fn person(&self, v: View, name: &str, t: Touch) -> Sprite { self.block(v, v.person(), Look::Blue, Icon::Person, name, "", t, false) }
    fn square(&self, v: View, r: Rect, icon: Icon, t: Touch) -> Sprite {
        let depth = 7.0; let y = r.y + match t { Touch::Down => 5.0, Touch::Hover => -1.0, Touch::Idle => 0.0 }; let h = r.h - depth; let foot = r.y + r.h; let k = 30.0 / 24.0; let at = |dy: f64, c: &str| format!(r#"<g transform="translate({} {}) scale({k})">{}</g>"#, n(r.x + (r.w - 30.0) / 2.0), n(y + (h - 30.0) / 2.0 + dy), icon.art(c)); let [light, face, low, side] = Look::Blue.colours();
        self.draw(v, Rect { x: r.x - 14.0, y: r.y - 12.0, w: r.w + 28.0, h: r.h + 34.0 }, &format!(r##"<defs><linearGradient id="face" x2="0" y2="1"><stop offset="0" stop-color="{light}"/><stop offset=".55" stop-color="{face}"/><stop offset="1" stop-color="{low}"/></linearGradient></defs><rect x="{0}" y="{1}" width="{2}" height="{3}" rx="16" fill="{SHADE}" fill-opacity=".4" {4}/><rect x="{5}" y="{6}" width="{7}" height="{8}" rx="19" fill="{NAVY}"/><rect x="{0}" y="{9}" width="{2}" height="{10}" rx="16" fill="{side}"/><rect x="{0}" y="{9}" width="{2}" height="{11}" rx="16" fill="url(#face)"/><rect x="{12}" y="{13}" width="{14}" height="{15}" rx="13.5" fill="white" fill-opacity="{16}" stroke="white" stroke-opacity=".38" stroke-width="2"/>{17}{18}"##,
            n(r.x), n(r.y + 6.0), n(r.w), n(r.h), soft(12.0), n(r.x - 3.0), n(y - 3.0), n(r.w + 6.0), n(foot - y + 6.0), n(y), n(foot - y), n(h), n(r.x + 2.5), n(y + 2.5), n(r.w - 5.0), n(h - 5.0), if t == Touch::Hover { 0.18 } else { 0.0 }, at(2.5, NAVY), at(0.0, CLOUD)))
    }

    // ---------------------------------------------------------------- pause and win
    /// Dimmed background with a heading, and a note beside it.
    fn heading(&self, v: View, x: f64, top: f64, title: &str, note: &str) -> String {
        let f = v.vw(4.4, 40.0, 70.0); let sh = [0.02, 0.04, 0.06, 0.075].map(|k| (k * f, k * f, 0.0, NAVY, 1.0)); let base = self.base(Font::Sign, f, top, f * 1.1); let nf = if v.big() { 23.0 } else { 19.0 };
        format!(r#"<rect width="{0}" height="{1}" fill="{WASH}" fill-opacity=".4"/><rect width="{0}" height="{1}" fill="url(#wash)"/>"#, v.w, v.h) + &self.text(Font::Sign, f, x, base, CLOUD, "", title, &sh)
            + &self.text(Font::Text(500), nf, x + self.width(Font::Sign, f, title) + 24.0, base, CLOUD, "", note, &[(0.0, 1.0, 2.0, SHADE, 0.8), (0.0, 0.0, 10.0, SHADE, 0.6)])
    }
    pub fn paused(&self, v: View, map: &str) -> Sprite { self.draw(v, Self::all(v), &self.heading(v, v.left(), v.menu(5.0).0, "Paused", map)) }
    pub fn choose(&self, v: View) -> Sprite {
        let last = v.pick(6); let f = if v.big() { 20.0 } else { 16.0 }; let y = last.y + last.h + 16.0; let hint = self.text(Font::Text(500), f, v.left(), self.base(Font::Text(500), f, y, 1.4 * f), CLOUD, "", "Type a seed, or press Tab to roll one. The same seed always gives the same map.", &[(0.0, 1.0, 2.0, SHADE, 0.8), (0.0, 0.0, 10.0, SHADE, 0.7)]);
        self.draw(v, Self::all(v), &(self.heading(v, v.left(), v.menu(4.0).0, "Random map", "") + &hint))
    }
    /// Block `i` of the map screen; see `View::pick`. `chosen` is the difficulty, 0 to 2.
    pub fn pick(&self, v: View, i: usize, chosen: usize, seed: &str, t: Touch) -> Sprite {
        if i == 3 { return self.seed_box(v, seed) }
        let (look, icon, label) = match i { 0..=2 => (if i == chosen { Look::Cheese } else { Look::Blue }, Icon::None, ["Easy", "Normal", "Hard"][i]), 4 => (Look::Blue, Icon::Dice, "Roll"), 5 => (Look::Cheese, Icon::Play, "Ride this map"), _ => (Look::Red, Icon::Back, "Back") }; self.block(v, v.pick(i), look, icon, label, "", t, false)
    }
    /// Dimmed background of the stock maps.
    pub fn stock(&self, v: View) -> Sprite { let c = v.stock(0); let b = v.stock(20); self.draw(v, Self::all(v), &(format!(r#"<rect width="{}" height="{}" fill="{WASH}" fill-opacity=".45"/>"#, v.w, v.h) + &self.heading(v, c.x, b.y, "Maps", ""))) }
    pub fn stock_button(&self, v: View, i: usize, t: Touch) -> Sprite { let (look, icon, label) = match i { 20 => (Look::Cheese, Icon::Dice, if v.w < 1100.0 { "Random" } else { "Random map" }), 22 => (Look::Blue, Icon::Person, "Online"), _ => (Look::Red, Icon::Back, "Back") }; self.block(v, v.stock(i), look, icon, label, "", t, false) }
    /// One stock map. `path` runs from the start to the finish, seen from above; `level` is the difficulty, 0 to 2; `mood` the time of day, 0 to 4.
    #[allow(clippy::too_many_arguments)]
    pub fn card(&self, v: View, i: usize, name: &str, level: usize, mood: usize, kind: &str, path: &[[f64; 2]], best: Option<f64>, place: Option<u32>, t: Touch, focus: bool) -> Sprite {
        let r = v.stock(i); let depth = (r.h * 0.06).round().max(4.0); let sink = match t { Touch::Down => depth - 1.0, Touch::Hover => -2.0, Touch::Idle => 0.0 }; let (x, y, w, h) = (r.x, r.y + sink, r.w, r.h - depth); let foot = r.y + r.h; let round = (h * 0.13).round(); let pad = h * 0.10; let [light, face, low, side] = Look::Blue.colours();
        let (tag, ink) = [("#7ccf6b", "Easy"), ("#ffd66b", "Normal"), ("#ff7a5c", "Hard")][level];
        let bar = |x: f64, y: f64, w: f64, h: f64, rx: f64, fill: &str, more: &str| format!(r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{fill}" {more}/>"#, n(x), n(y), n(w), n(h), n(rx));
        let mut o = format!(r##"<defs><linearGradient id="face" x2="0" y2="1"><stop offset="0" stop-color="{light}"/><stop offset=".4" stop-color="{face}"/><stop offset="1" stop-color="{low}"/></linearGradient></defs>"##);
        if focus || t == Touch::Hover { o += &bar(x - 6.0, y - 6.0, w + 12.0, foot - y + 12.0, round + 6.0, CLOUD, if focus { "" } else { r#"fill-opacity=".5""# }) }
        o += &(bar(x - 3.0, y - 3.0, w + 6.0, foot - y + 6.0, round + 3.0, NAVY, "") + &bar(x, y, w, foot - y, round, side, "") + &bar(x, y, w, h, round, "url(#face)", "") + &bar(x + 2.0, y + 2.0, w - 4.0, h - 4.0, round - 2.0, "white", &format!(r#"fill-opacity="{}" stroke="white" stroke-opacity=".34" stroke-width="1.5""#, if t == Touch::Hover { 0.12 } else { 0.0 })));
        // name, then the route in a dark window, then difficulty and best time
        let mut f = h * 0.19; let wide = self.width(Font::Sign, f, name); let room = v.rank(i, place).x - r.x - pad * 1.8; if wide > room { f *= room / wide } let out = format!(r#"stroke="{NAVY}" stroke-width="{}" stroke-linejoin="round" paint-order="stroke""#, n(f * 0.17)); o += &self.text(Font::Sign, f, x + pad, y + h * 0.215, CLOUD, &out, name, &[]);
        let win = Rect { x: x + pad, y: y + h * 0.29, w: w - pad * 2.0, h: h * 0.44 }; o += &bar(win.x, win.y, win.w, win.h, round * 0.6, [NAVY, "#8a4a78", "#b0522a", "#56616b", "#050a1f"][mood], r#"fill-opacity=".62""#);
        let (lo, hi) = path.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(a, b), p| ([a[0].min(p[0]), a[1].min(p[1])], [b[0].max(p[0]), b[1].max(p[1])])); let m = h * 0.07; let strip = h * 0.09; /* for the kind of map */ let k = ((win.w - m * 2.0) / (hi[0] - lo[0]).max(1.0)).min((win.h - strip - m * 2.0) / (hi[1] - lo[1]).max(1.0));
        let at = |p: &[f64; 2]| (win.x + win.w / 2.0 + (p[0] - (lo[0] + hi[0]) / 2.0) * k, win.y + (win.h + strip) / 2.0 + (p[1] - (lo[1] + hi[1]) / 2.0) * k); let line: Vec<String> = path.iter().map(|p| { let (x, y) = at(p); format!("{} {}", n(x), n(y)) }).collect();
        if let [a, .., b] = path { let ((ax, ay), (bx, by)) = (at(a), at(b)); let dot = n(h * 0.035); let _ = write!(o, r#"<path d="M{}" fill="none" stroke="{CLOUD}" stroke-opacity=".92" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/><circle cx="{}" cy="{}" r="{dot}" fill="{CLOUD}"/><circle cx="{}" cy="{}" r="{dot}" fill="{GOLD}" stroke="{NAVY}" stroke-width="1"/>"#, line.join("L"), n((h * 0.022).max(1.6)), n(ax), n(ay), n(bx), n(by)); }
        o += &self.text(Font::Text(500), h * 0.095, win.x + m * 0.9, win.y + h * 0.105, CLOUD, r#"fill-opacity=".75""#, kind, &[]);
        let sf = h * 0.115; let text = Font::Text(600); let (ty, th) = (y + h * 0.78, h * 0.15); let base = self.base(text, sf, ty, th); let tw = self.width(text, sf, ink) + sf * 1.1; o += &(bar(x + pad, ty, tw, th, th / 2.0, tag, "") + &self.text(text, sf, x + pad + sf * 0.55, base, NAVY, "", ink, &[]));
        o += &self.text(text, sf * 1.08, x + w - pad, base, CLOUD, r#"text-anchor="end""#, &best.map_or("Not finished yet".into(), time), &[(0.0, 1.0, 1.0, SHADE, 0.7)]);
        self.draw(v, Rect { x: r.x - 9.0, y: r.y - 11.0, w: r.w + 18.0, h: r.h + 20.0 }, &o)
    }
    /// Background of the settings, with a hint under the rows.
    pub fn settings(&self, v: View, title: &str, hint: &str) -> Sprite {
        let (a, b) = (v.setting(0), v.setting(10)); let f = v.vw(4.4, 40.0, 70.0); let hf = if v.big() { 19.0 } else { 15.0 }; let y = b.y + b.h + 10.0; self.draw(v, Self::all(v), &(self.heading(v, a.x, a.y - f * 1.1 - v.vh(1.8, 6.0, 20.0), title, "") + &self.text(Font::Text(500), hf, a.x, self.base(Font::Text(500), hf, y, 1.4 * hf), CLOUD, "", hint, &[(0.0, 1.0, 2.0, SHADE, 0.8), (0.0, 0.0, 10.0, SHADE, 0.7)])))
    }
    /// A page tab, or Back and Reset.
    pub fn setting_button(&self, v: View, i: usize, chosen: bool, t: Touch, focus: bool) -> Sprite { let (look, icon, label) = match i { 0..=2 => (if chosen { Look::Cheese } else { Look::Blue }, Icon::None, ["Graphics", "Audio", "Controls"][i]), 10 => (Look::Red, Icon::Back, "Back"), _ => (Look::Blue, Icon::Again, "Reset") }; self.block(v, v.setting(i), look, icon, label, "", t, focus) }
    /// One setting: its name, a slider from 0 to 1 if it has one, and its value.
    #[allow(clippy::too_many_arguments)]
    pub fn setting_row(&self, v: View, i: usize, label: &str, level: Option<f64>, value: &str, waiting: bool, t: Touch, focus: bool) -> Sprite {
        let r = v.setting(i); let f = r.h * 0.40; let text = Font::Text(600); let round = r.h * 0.24; let base = r.y + r.h / 2.0 + 0.35 * f; let pad = r.h * 0.36; let bar = |x: f64, y: f64, w: f64, h: f64, rx: f64, fill: &str, more: &str| format!(r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{fill}" {more}/>"#, n(x), n(y), n(w), n(h), n(rx));
        let ring = if focus { "#ffd66b" } else if t != Touch::Idle { "#6fb1ea" } else { "#31567f" }; let mut o = bar(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, round + 3.0, NAVY, "") + &bar(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, round, if waiting { "#6b4a10" } else if t != Touch::Idle { "#274a73" } else { "#1d3a5c" }, &format!(r#"stroke="{ring}" stroke-width="2""#)) + &self.text(text, f, r.x + pad, base, CLOUD, "", label, &[]);
        if let Some(k) = level { let s = v.slider(i); let (y, h) = (r.y + r.h / 2.0, r.h * 0.16); o += &(bar(s.x, y - h / 2.0, s.w, h, h / 2.0, "#0c1c30", "") + &bar(s.x, y - h / 2.0, (s.w * k).max(h), h, h / 2.0, GOLD, "") + &format!(r#"<circle cx="{}" cy="{}" r="{}" fill="{CLOUD}" stroke="{NAVY}" stroke-width="2"/>"#, n(s.x + s.w * k), n(y), n(r.h * 0.20))) }
        o += &self.text(text, f, r.x + r.w - pad, base, if waiting { CLOUD } else { GOLD }, r#"text-anchor="end""#, value, &[]); self.draw(v, Rect { x: r.x - 6.0, y: r.y - 6.0, w: r.w + 12.0, h: r.h + 12.0 }, &o)
    }
    pub fn rank(&self, v: View, i: usize, place: Option<u32>, t: Touch) -> Sprite { self.block(v, v.rank(i, place), Look::Cheese, Icon::Cup, &place.map_or(String::new(), |p| format!("#{p}")), "", t, false) }
    /// The frame counter, in the bottom corner where nothing else is.
    pub fn counter(&self, v: View, s: &str) -> Sprite { self.draw(v, Rect { x: 8.0, y: v.h - 32.0, w: 130.0, h: 30.0 }, &self.text(Font::Text(600), 17.0, 14.0, v.h - 12.0, CLOUD, "", s, &[(0.0, 1.0, 2.0, SHADE, 0.9), (0.0, 0.0, 6.0, SHADE, 0.7)])) }
    fn seed_box(&self, v: View, seed: &str) -> Sprite {
        let r = v.pick(3); let t = Font::Text(600); let mut f = r.h * 0.42; let wide = self.width(t, f, seed); let room = r.w - r.h * 0.6; if wide > room { f *= room / wide } let x = r.x + r.h * 0.28; let base = r.y + r.h / 2.0 + 0.35 * f; let end = x + self.width(t, f, seed) + 3.0;
        let o = format!(r##"<rect x="{}" y="{}" width="{}" height="{}" rx="18" fill="{NAVY}"/><rect x="{}" y="{}" width="{}" height="{}" rx="14" fill="#1d3a5c" stroke="#6fb1ea" stroke-width="2"/><rect x="{}" y="{}" width="2.500" height="{}" fill="{GOLD}"/>"##, n(r.x - 4.0), n(r.y - 4.0), n(r.w + 8.0), n(r.h + 8.0), n(r.x + 1.0), n(r.y + 1.0), n(r.w - 2.0), n(r.h - 2.0), n(end), n(r.y + r.h * 0.24), n(r.h * 0.52));
        let words = if seed.is_empty() { self.text(Font::Text(500), f * 0.8, end + 8.0, base - 0.07 * f, "#a9bdd3", "", "Type a seed", &[]) } else { self.text(t, f, x, base, CLOUD, "", seed, &[]) }; self.draw(v, Rect { x: r.x - 6.0, y: r.y - 6.0, w: r.w + 12.0, h: r.h + 12.0 }, &(o + &words))
    }
    pub fn maps(&self, v: View, won: bool, t: Touch) -> Sprite { self.block(v, v.maps(won), Look::Blue, Icon::Map, "Maps", "", t, false) }
    pub fn menu_item(&self, v: View, i: usize, t: Touch, focus: bool) -> Sprite { let (look, icon, label) = [(Look::Cheese, Icon::Play, "Resume"), (Look::Blue, Icon::Flag, "Last checkpoint"), (Look::Red, Icon::Again, "Start over"), (Look::Blue, Icon::Map, "Maps"), (Look::Blue, Icon::Sliders, "Settings")][i]; self.block(v, v.menu_item(i), look, icon, label, "", t, focus) }
    /// The result card without its button.
    pub fn win(&self, v: View, map: &str, t: f64, best: f64, falls: u32, place: Option<u32>) -> Sprite {
        let c = v.card(); let big = v.big(); let (px, py, hf, tf, rf) = if big { (36.0, 32.0, 36.0, 104.0, 23.0) } else { (28.0, 24.0, 29.0, 82.0, 19.0) }; let record = t <= best + 1e-3; let x = c.x + px; let right = c.x + c.w - px; let text = Font::Text(500); let block = |dy: f64, b: f64, f: &str, a: f64| format!(r#"<rect x="{}" y="{}" width="{}" height="{}" rx="14" fill="{f}" fill-opacity="{a}" {}/>"#, n(c.x), n(c.y + dy), n(c.w), n(c.h), soft(b));
        let mut o = block(18.0, 44.0, SHADE, 0.42) + &block(2.0, 4.0, SHADE, 0.4) + &block(0.0, 0.0, "url(#card)", 1.0) + &format!(r#"<path d="M{0} {1}a14 14 0 0 1 14 -14h{2}a14 14 0 0 1 14 14v1a14 14 0 0 0 -14 -14h-{2}a14 14 0 0 0 -14 14z" fill="rgb(190,216,245)" fill-opacity=".28"/>"#, n(c.x), n(c.y + 14.0), n(c.w - 28.0));
        let mut y = c.y + py; o += &self.text(Font::Sign, hf, x, self.base(Font::Sign, hf, y, 1.15 * hf), GOLD, "", "You made it across", &[]); y += 1.15 * hf + 10.0; o += &self.text(Font::Text(600), tf, x - 3.0, self.base(Font::Text(600), tf, y, tf), CLOUD, r#"letter-spacing="-0.02em""#, &time(t), &[]); y += tf + 12.0;
        let mine = format!("{}{}", if record { "Your best yet" } else { "Best" }, place.map_or(String::new(), |p| format!(", #{p}"))); for (k, val) in [(mine.as_str(), time(if record { t } else { best })), ("Falls", if falls == 0 { "none".into() } else { falls.to_string() }), ("Map", map.into())] { let _ = write!(o, r#"<rect x="{}" y="{}" width="{}" height="1" fill="rgb(190,216,245)" fill-opacity=".2"/>"#, n(x), n(y), n(right - x)); let base = self.base(text, rf, y + 10.0, 1.2 * rf); o += &self.text(text, rf, x, base, "#c6d6e8", "", k, &[]); o += &self.text(text, rf, right, base, CLOUD, r#"text-anchor="end""#, &val, &[]); y += 19.0 + 1.2 * rf }
        self.draw(v, Rect { x: c.x - 48.0, y: c.y - 30.0, w: c.w + 96.0, h: c.h + 100.0 }, &o)
    }

    // ---------------------------------------------------------------- riding
    /// One passing line across the screen after a wipe-out.
    pub fn line(&self, v: View, s: &str) -> Sprite {
        let f = v.vw(2.7, 27.0, 44.0); let d = self.board(v).at; let y = (14.0 + v.h * 0.13).max(d.y + d.h + 14.0); /* below the boost meter */ let mut sh: Vec<Shadow> = [0.02, 0.04, 0.06, 0.08, -0.02].map(|k| (k * f, k * f, 0.0, NAVY, 1.0)).to_vec(); sh.push((0.0, 0.1 * f, 0.5 * f, SHADE, 0.5));
        let w = self.width(Font::Sign, f, s) + 3.0 * f; self.draw(v, Rect { x: ((v.w - w) / 2.0).floor(), y: y - f, w, h: 3.2 * f }, &self.text(Font::Sign, f, v.w / 2.0, self.base(Font::Sign, f, y, 1.15 * f), CLOUD, r#"text-anchor="middle""#, s, &sh))
    }
    pub fn board(&self, v: View) -> Board { Board::new(v) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Icon { None, Map, Dice, Back, Pause, Play, Again, Flag, Sliders, Person, Cup, /// true when sound is on
    Sound(bool) }
impl Icon {
    /// Drawn in a 24 x 24 square.
    fn art(self, c: &str) -> String {
        let line = |d: &str| format!(r#"<path d="{d}" fill="none" stroke="{c}" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"/>"#); let solid = |d: &str| format!(r#"<path d="{d}" fill="{c}" stroke="{c}" stroke-width="2" stroke-linejoin="round"/>"#);
        match self {
            Icon::None => String::new(), Icon::Cup => solid("M7 3.500h10v6a5 5 0 0 1 -10 0z") + &line("M12 15v4.500M8 20.500h8") + &format!(r#"<path d="M6.500 5H3v1.500a4 4 0 0 0 4 4M17.500 5H21v1.500a4 4 0 0 1 -4 4" fill="none" stroke="{c}" stroke-width="2"/>"#), Icon::Map => solid("M3 6.2l5.4 -2.4v14l-5.400 2.400z") + &solid("M10.600 3.800l4.800 2.400v14l-4.800 -2.400z") + &solid("M17.600 6.200l4 -2.400v14l-4 2.400z"), Icon::Back => line("M20 12H5M11 5.500L4.500 12l6.500 6.500"),
            Icon::Dice => format!(r#"<path fill-rule="evenodd" fill="{c}" d="M6.5 2.500h11a4 4 0 0 1 4 4v11a4 4 0 0 1 -4 4h-11a4 4 0 0 1 -4 -4v-11a4 4 0 0 1 4 -4z{}"/>"#, [(8.0, 8.0), (16.0, 8.0), (12.0, 12.0), (8.0, 16.0), (16.0, 16.0)].map(|(x, y)| format!("M{} {y}a1.900 1.900 0 1 0 3.800 0a1.900 1.900 0 1 0 -3.800 0z", x - 1.9)).concat()),
            Icon::Pause => format!(r#"<g fill="{c}"><rect x="4.4" y="3" width="6" height="18" rx="1.8"/><rect x="13.6" y="3" width="6" height="18" rx="1.8"/></g>"#), Icon::Play => solid("M6 3.4L20.4 12L6 20.6z"), Icon::Again => line("M19.6 13.6a8 8 0 1 1 -2.3 -7.2") + &solid("M20.6 2.4v6.4h-6.4z"), Icon::Flag => line("M5 21.4V3") + &solid("M6 3.6c4.4 -2.4 7 2.2 13.6 .2v9.4c-6.600 2 -9.200 -2.600 -13.600 -.2z"),
            Icon::Person => format!(r#"<circle cx="12" cy="7.500" r="4.600" fill="{c}"/>"#) + &solid("M3.600 20.600c0 -9 16.800 -9 16.800 0z"), Icon::Sliders => line("M4 6.500h16M4 17.500h16") + &format!(r#"<circle cx="15.500" cy="6.500" r="3.700" fill="{c}"/><circle cx="8.500" cy="17.500" r="3.700" fill="{c}"/>"#), Icon::Sound(on) => solid("M3.200 9.200v5.600h4L12 19V5L7.200 9.200z") + &if on { line("M16 9a4.300 4.300 0 0 1 0 6").replace("3.2", "2.6") + &line("M18.800 6a8.600 8.600 0 0 1 0 12").replace("3.2", "2.6") } else { line("M16.200 9.400l5.200 5.200M21.400 9.400l-5.200 5.200").replace("3.2", "2.6") },
        }
    }
}
/// Paint for a block: lit top, face, lower face, side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Look { Cheese, Blue, Red }
impl Look { fn colours(self) -> [&'static str; 4] { match self { Look::Cheese => ["#ffdc7a", "#f9bd36", "#f0a81c", "#a8650a"], Look::Blue => ["#6fb1ea", "#3f86c8", "#3172b1", "#1b4675"], Look::Red => ["#ff8a6b", "#e8553a", "#cf4128", "#7f2213"] } } }
/// A blur given as a CSS radius; `draw` adds the matching filter.
fn soft(radius: f64) -> String { if radius > 0.0 { format!(r#"filter="url(#b{})""#, (radius * 100.0).round()) } else { String::new() } }
const DEFS: &str = r##"<linearGradient id="wash"><stop offset="0" stop-color="#103e74" stop-opacity=".74"/><stop offset=".24" stop-color="#103e74" stop-opacity=".58"/><stop offset=".42" stop-color="#103e74" stop-opacity=".24"/><stop offset=".58" stop-color="#103e74" stop-opacity="0"/></linearGradient>
<linearGradient id="sky" x2="0" y2="1"><stop offset="0" stop-color="#1c4f86"/><stop offset=".48" stop-color="#3b7cb8"/><stop offset=".82" stop-color="#7fb1da"/><stop offset="1" stop-color="#b4d2e8"/></linearGradient>
<linearGradient id="card" x2="0" y2="1"><stop offset="0" stop-color="#19334f"/><stop offset=".6" stop-color="#12263f"/><stop offset="1" stop-color="#0f2036"/></linearGradient><linearGradient id="plate" x2="0" y2="1"><stop offset="0" stop-color="#21415f"/><stop offset=".5" stop-color="#152c48"/><stop offset="1" stop-color="#10223a"/></linearGradient>"##;

/// The curved balance board: time at the left end, speed at the right, a needle between them.
#[derive(Clone, Copy, Debug)] pub struct Board { v: View, pub at: Rect, big: bool, small: bool, band: f64, up: f64, r: f64, half: f64, cx: f64, cy: f64, span: f64, rb: f64 }
impl Board {
    fn new(v: View) -> Self {
        let big = v.w >= 1500.0; let small = v.w < 760.0 || v.h <= 430.0; let w = if big { 500.0 } else if small { (v.w - 86.0).clamp(262.0, 288.0) } else { 384.0 }; let (band, up) = if big { (54.0, 20.0) } else if small { (38.0, 11.0) } else { (44.0, 15.0) };
        let r = w * 1.3; let half = (w / 2.0 / (r + band / 2.0)).asin(); let h = (up + band + (r - band / 2.0) * (1.0 - half.cos()) + 4.0).ceil(); let cy = h - 4.0 - band / 2.0 - r; Board { v, at: Rect { x: (v.w - w) / 2.0, y: 14.0, w, h }, big, small, band, up, r, half, cx: w / 2.0, cy, span: half * if small { 0.41 } else { 0.45 }, rb: r + band / 2.0 - if small { 9.0 } else if big { 14.0 } else { 11.5 } }
    }
    fn p(&self, r: f64, a: f64) -> String { format!("{} {}", n(self.cx + r * a.sin()), n(self.cy + r * a.cos())) }
    fn arc(&self, r: f64, a: f64, b: f64) -> String { format!("M{}A{r} {r} 0 0 0 {}", self.p(r, a), self.p(r, b)) }
    fn sector(&self, r0: f64, r1: f64, a: f64, k: f64) -> String { let p = |r, a| self.p(r, a); format!("M{}A{r1} {r1} 0 0 0 {}Q{} {}L{}Q{} {}A{r0} {r0} 0 0 1 {}Q{} {}L{}Q{} {}Z", p(r1, -a + k / r1), p(r1, a - k / r1), p(r1, a), p(r1 - k, a), p(r0 + k, a), p(r0, a), p(r0, a - k / r0), p(r0, -a + k / r0), p(r0, -a), p(r0 + k, -a), p(r1 - k, -a), p(r1, -a), p(r1, -a + k / r1)) }
    fn paint(&self, ui: &Ui, body: &str) -> Sprite { const M: f64 = 24.0; let a = self.at; ui.draw(self.v, Rect { x: a.x - M, y: a.y - 14.0, w: a.w + 2.0 * M, h: a.h + 14.0 + M }, &format!(r#"<g transform="translate({} {})">{body}</g>"#, n(a.x), n(a.y))) }
    pub fn plate(&self, ui: &Ui) -> Sprite {
        let (ro, ri, s, b) = (self.r + self.band / 2.0, self.r - self.band / 2.0, self.span, self.rb); let q = if self.big { 12.0 } else { 9.0 }; let shape = self.sector(ri, ro, self.half, q); let thick = if self.small { 4.0 } else if self.big { 6.0 } else { 5.0 }; let len = self.band * 0.2; let mut ticks = String::new();
        for i in -10i32..=10 { let a = i as f64 / 10.0 * s; let five = i % 5 == 0; let l = len * if i == 0 { 1.9 } else if five { 1.35 } else { 0.8 }; let _ = write!(ticks, r#"<path d="M{}L{}" stroke-width="{}" stroke-opacity="{}"/>"#, self.p(b, a), self.p(b - l, a), if five { 2.0 } else { 1.2 }, if five { 1.0 } else { 0.6 }); }
        self.paint(ui, &format!(r##"<path d="{shape}" transform="translate(0 3)" fill="{SHADE}" fill-opacity=".36" {}/><path d="{shape}" fill="url(#plate)" fill-opacity=".95"/><path d="{}" fill="none" stroke="#bcd6f0" stroke-opacity=".34" stroke-width="1"/><g fill="none" stroke="{CLOUD}">{ticks}<g stroke-linecap="round"><path d="{}" stroke-width="1.4" stroke-opacity=".55"/><path d="{}{}" stroke="#ff5a36" stroke-width="{thick}"/></g></g>"##, soft(16.0), self.sector(ri + 0.75, ro - 0.75, self.half - 0.75 / self.r, q - 0.75), self.arc(b + thick * 0.72, -s * 0.7, s * 0.7), self.arc(b + thick * 0.5, -s * 1.02, -s * 0.74), self.arc(b + thick * 0.5, s * 0.74, s * 1.02)))
    }
    /// `speed` in cm/s; `gold` right after a checkpoint.
    pub fn digits(&self, ui: &Ui, seconds: f64, speed: u32, gold: bool) -> Sprite {
        let (f, u) = if self.big { (33.0, 17.0) } else if self.small { (20.0, 13.5) } else { (26.0, 13.5) }; let side = self.half * 0.735; let uw = u * 2.35; let fill = if gold { GOLD } else { CLOUD }; let mut o = String::new();
        let mut glyph = |s: &str, size: f64, weight: u16, fill: &str, a: f64| { o += &format!(r#"<g transform="translate({}) rotate({})">{}</g>"#, self.p(self.r, a), n(-a * 180.0 / PI), ui.text(Font::Text(weight), size, 0.0, 0.35 * size, fill, r#"text-anchor="middle""#, s, &[])) };
        let mut row = |s: &str, centre: f64, extra: f64| { let w = |c: char| f * if c == ':' || c == '.' { 0.27 } else { 0.545 }; let mut x = -(s.chars().map(w).sum::<f64>() + extra) / 2.0; for c in s.chars() { if c != ' ' { glyph(&c.to_string(), f, 600, fill, centre + (x + w(c) / 2.0) / self.r) } x += w(c) } centre + x / self.r }; // fixed-width cells, so figures never shuffle
        row(&time(seconds), -side, 0.0); let end = row(&format!("{speed:2}"), side, uw + 4.0); glyph("cm/s", u, 500, if gold { GOLD } else { "#b9cbe0" }, end + (4.0 + uw / 2.0) / self.r); self.paint(ui, &o)
    }
    /// The boost under the dial: how full it is, 0 to 1, whether there is enough to begin, and whether it is in use.
    pub fn boost(&self, ui: &Ui, k: f64, ready: bool, on: bool) -> Sprite {
        let thick = if self.big { 9.0 } else if self.small { 6.0 } else { 7.5 }; let r = self.r + self.band / 2.0 + thick * 0.5 + 5.0; let a = self.half * 0.62; let k = k.clamp(0.0, 1.0); let fill = if on { "#ff7a3d" } else if ready { GOLD } else { "#7f93ab" }; let glow = if on { format!(r##"<path d="{}" stroke="#ffb52e" stroke-opacity=".45" stroke-width="{}"/>"##, self.arc(r, -a, -a + 2.0 * a * k.max(0.01)), thick * 1.9) /* no blur: this is redrawn all through a boost */ } else { String::new() };
        let bar = if k > 0.01 { format!(r#"<path d="{0}" stroke="{fill}" stroke-width="{1}"/><path d="{2}" stroke="white" stroke-opacity=".35" stroke-width="{3}"/>"#, self.arc(r, -a, -a + 2.0 * a * k), thick - 2.0, self.arc(r - thick * 0.18, -a, -a + 2.0 * a * k), thick * 0.2) } else { String::new() };
        self.paint(ui, &format!(r##"<g fill="none" stroke-linecap="round"><path d="{0}" stroke="{NAVY}" stroke-width="{1}" stroke-opacity=".92"/><path d="{0}" stroke="#33506f" stroke-width="{2}"/>{glow}{bar}</g>"##, self.arc(r, -a, a), thick + 4.0, thick - 2.0))
    }
    /// The needle; `k` is the lean, 1 = the limit.
    pub fn hand(&self, ui: &Ui, k: f64) -> Sprite {
        let k = k.clamp(-1.1, 1.1); let (tip, top) = (self.cy + self.rb - 1.0, self.cy + self.r - self.band / 2.0 - self.up * 0.8); let w = if self.small { 3.6 } else if self.big { 5.4 } else { 4.4 }; let turn = -k * self.span * 180.0 / PI; let d = format!("M{} {}L{} {}A{w} {w} 0 0 1 {} {}Z", n(self.cx), n(tip), n(self.cx - w), n(top + w), n(self.cx + w), n(top + w)); let c = needle(k.abs()); let spin = format!("rotate({} {} {})", n(turn), n(self.cx), n(self.cy));
        self.paint(ui, &format!(r##"<path d="{d}" transform="translate(0 1.5) {spin}" fill="rgb(3,10,22)" stroke="rgb(3,10,22)" stroke-width="1.6" opacity=".55" {}/><path d="{d}" transform="{spin}" fill="none" stroke="#0d1d33" stroke-width="1.6" stroke-linejoin="round"/><path d="{d}" transform="{spin}" fill="rgb({},{},{})"/>"##, soft(2.0), c[0], c[1], c[2]))
    }
}
fn needle(a: f64) -> [u8; 3] { const C: [(f64, [f64; 3]); 5] = [(0.0, [253.0, 252.0, 248.0]), (0.3, [253.0, 252.0, 248.0]), (0.6, [255.0, 200.0, 70.0]), (0.8, [255.0, 138.0, 36.0]), (1.0, [255.0, 66.0, 34.0])]; let i = C.iter().skip(1).position(|c| a <= c.0).unwrap_or(3); let ((p, c), (q, d)) = (C[i], C[i + 1]); let k = ((a - p) / (q - p)).clamp(0.0, 1.0); std::array::from_fn(|j| (c[j] + (d[j] - c[j]) * k).round() as u8) }
