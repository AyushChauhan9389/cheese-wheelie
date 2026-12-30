//! Shows the screens and works out what was clicked. The pictures come from cheese-ui; here they fade, slide and react. Ported from js/ui.js.
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}}; use cheese_core::{generate::{Difficulty, MapCode, SEED_MAX}, physics::Crash}; use cheese_render::WHEELS; use cheese_ui::{Icon, Look, Rect as Area, Sprite as Art, Touch, Ui, View}; use crate::{online::{Board, NEW, Online, stock}, save::Save, settings::{ACTIONS, Page}}; use std::collections::HashMap;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub enum Screen { #[default] Loading, Title, /// the 20 maps that come with the game
    Stock, Random, Ride, Paused, Settings, /// the account or the shared maps
    Online, /// the wheels to choose from
    Skins, Win }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Click { Play, Maps, Level(Difficulty), Seed, Roll, RideMap, Stock(usize), Random, /// between the official and the legacy maps
    Legacy, Back, Again, Pause, Resume, Retry, Restart, Sound, Quality, Settings, Page(Page), /// a row of the settings: clicked, or a slider moved to this value
    Set(usize, Option<u8>), /// a row moved one step with the arrow keys
    Nudge(usize, i8), ResetControls, Update, Skins, /// one of the wheels
    Wheel(usize), Online(Board), /// the leaderboard of a stock map
    Times(usize), /// a button of the online screens, counted as in the settings
    Sheet(usize) }
/// Every picture on screen, from back to front.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] enum Layer { Title, Play, Maps, Shelf, /// 20 stock maps, then Random map, Back, Online and Legacy
    Map(usize), /// the ranking button on a stock map
    Rank(usize), Choose, Person, Wheel, News, Rack, /// the wheels, then Back
    Skin(usize), Pick(usize), Plate, Digits, Hand, Line, Pause, Item(usize), Card, Again, Corner, Gear, Board, /// tabs, rows, Back and Reset
    Setting(usize), Fps, Veil, Progress }
fn order() -> Vec<Layer> {
    use Layer::*; let mut o = vec![Title, Play, Shelf]; o.extend((0..24).map(Map)); o.extend((0..20).map(Rank)); o.push(Choose); o.extend((0..PICKS.len()).map(Pick)); o.extend([Plate, Digits, Hand, Line, Pause]); o.extend((0..MENU.len()).map(Item)); o.extend([Card, Again, Maps, Corner, Gear, Person, Wheel, News, Rack]); o.extend((0..8).map(Skin)); o.push(Board); o.extend((0..12).map(Setting)); o.extend([Fps, Veil, Progress]); o
}
#[derive(Clone, Copy)] struct Shown { entity: Entity, at: Vec2, size: Vec2, alpha: f32 }
pub struct Hud { pub time: f64, pub speed: f64, pub lean: f64, pub checkpoint: usize }
#[derive(Default)] pub struct Result { pub time: f64, pub best: f64, pub falls: u32 }
pub struct Screens { ui: Ui, view: View, layers: HashMap<Layer, Shown>, drawn: HashMap<Layer, String>, screen: Screen, since: f64, pub progress: (f64, String), speed: f64, passed: f64, cp: usize, line: Option<(&'static str, f64)>, pub page: Page, /// the action waiting for a new key
    pub waiting: Option<usize>, /// where the settings were opened from
    from: Screen, pub fps: Option<u32>, /// what the button for a new version says
    pub news: Option<String>, /// the place on the leaderboard, after riding an official map
    pub place: Option<u32>, /// the stock map that is outlined: ridden or looked at last, or moved to with the arrow keys
    pub chosen: usize, /// of every wheel, for its card
    pub pictures: Vec<image::RgbaImage>, pub result: Result, pub chooser: Chooser, /// name of the course being ridden
    pub map: String, /// best time on each stock map
    pub bests: Vec<Option<f64>>, order: Vec<Layer>, focus: Option<usize>, hits: Vec<(Click, Area, Layer)>, slide: [f32; 2] }
fn place(o: &Online, i: usize) -> Option<u32> { o.place(stock().get(i)?.code.as_ref()).map(|m| m.rank) }
fn wiped(c: Crash) -> &'static str { match c { Crash::Topple => "Lost your balance", Crash::Fall => "Missed the deck", Crash::Log => "Swatted by a log", Crash::Bonk => "Straight into it", Crash::Sweep => "Swept off your wheel", Crash::Goo => "Splatted with cheese", Crash::Ball => "Bowled over", Crash::Trap => "Snapped by a mousetrap", Crash::Press => "Squashed flat" } }
const MENU: [Click; 5] = [Click::Resume, Click::Retry, Click::Restart, Click::Maps, Click::Settings];
/// The rows of a settings page: name, slider position from 0 to 10, and value.
fn rows(page: Page, s: &Save, waiting: Option<usize>) -> Vec<(&'static str, Option<u8>, String)> {
    let c = &s.settings; let on = |b: bool| if b { "On" } else { "Off" }.to_string(); let bar = |n, v: u8| (n, Some(v.min(10)), format!("{}%", v.min(10) as u32 * 10));
    match page {
        Page::Graphics => vec![("Detail", None, match s.quality.as_str() { "low" => "Low", "medium" => "Medium", _ => "High" }.into()), ("Fullscreen", None, on(c.fullscreen)), ("VSync", None, on(c.vsync)), ("Low latency", None, on(c.low_latency)), ("Frame counter", None, on(c.fps)), ("Camera shake", None, on(c.shake))],
        Page::Audio => vec![("Sound", None, on(!s.muted)), bar("Master volume", c.master), bar("Effects", c.effects), bar("Rolling and wind", c.ambience)],
        Page::Controls => { let mut v: Vec<_> = ACTIONS.iter().enumerate().map(|(i, a)| (*a, None, if waiting == Some(i) { "Press a key".into() } else { c.key_label(i) })).collect(); v.push(("Steering", Some(c.steering.min(10)), format!("{:.0}%", c.steer() * 100.0))); v }
    }
}
const PICKS: [Click; 7] = [Click::Level(Difficulty::Easy), Click::Level(Difficulty::Normal), Click::Level(Difficulty::Hard), Click::Seed, Click::Roll, Click::RideMap, Click::Back];
/// What has been picked and typed on the map screen.
#[derive(Default)] pub struct Chooser { pub difficulty: Difficulty, pub seed: String }
impl Chooser {
    /// A whole code such as HARD-K7QF2M can be typed as well: the dash turns the first part into the difficulty.
    pub fn type_key(&mut self, c: char) {
        if c == '-' { if let Some(d) = Difficulty::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(&self.seed)) { self.difficulty = d; self.seed.clear() } }
        else if c.is_ascii_alphanumeric() && self.seed.len() < SEED_MAX { self.seed.push(c.to_ascii_uppercase()) }
    }
    pub fn code(&self) -> Option<MapCode> { MapCode::new(self.difficulty, &self.seed) }
    pub fn roll(&mut self) { use std::hash::{BuildHasher, Hasher}; self.seed = MapCode::random(self.difficulty, std::hash::RandomState::new().build_hasher().finish()).seed().into() }
}
/// What the pointer and menu keys did this frame.
#[derive(Default, Clone, Copy)] pub struct Pointer { pub at: Option<Vec2>, pub pressed: bool, pub released: bool, pub down: bool, pub up_key: bool, pub down_key: bool, pub left_key: bool, pub right_key: bool, pub enter: bool, pub space: bool }
impl Screens {
    pub fn new(ui: Ui, commands: &mut Commands) -> Self {
        let layers = order().iter().enumerate().map(|(i, l)| { let e = commands.spawn((Node { position_type: PositionType::Absolute, ..default() }, ImageNode::default(), Visibility::Hidden, GlobalZIndex(i as i32))).id(); (*l, Shown { entity: e, at: Vec2::ZERO, size: Vec2::ZERO, alpha: matches!(l, Layer::Veil | Layer::Progress) as u8 as f32 }) }).collect();
        Screens { ui, view: View { w: 0.0, h: 0.0, scale: 1.0 }, layers, drawn: HashMap::new(), screen: Screen::Loading, since: 0.0, progress: (0.02, "Warming up".into()), speed: 0.0, passed: 0.0, cp: 0, line: None, page: Page::default(), waiting: None, from: Screen::Title, fps: None, news: None, place: None, chosen: 0, pictures: vec![], result: Result::default(), chooser: Chooser::default(), map: String::new(), bests: vec![None; NEW * 2], order: order(), focus: None, hits: vec![], slide: [-12.0, 14.0] }
    }
    /// The first map on the page that shows the chosen one: the official or the legacy maps.
    fn first(&self) -> usize { if self.chosen < NEW { 0 } else { NEW } }
    pub fn turn_page(&mut self) { self.chosen = NEW - self.first(); self.since = 0.0 }
    fn marked(&self, i: usize) -> bool { self.chosen == self.first() + i }
    /// The pointer on a card, but not on its ranking button.
    fn over(&self, p: &Pointer, i: usize) -> Touch { if self.hot(p, Layer::Rank(i)) == Touch::Idle { self.hot(p, Layer::Map(i)) } else { Touch::Idle } }
    pub fn screen(&self) -> Screen { self.screen }
    pub fn go(&mut self, s: Screen) { if self.screen != s { self.screen = s; self.since = 0.0; self.focus = None; if s == Screen::Win { self.line = None; self.slide[1] = 14.0 } if s == Screen::Loading { for l in [Layer::Veil, Layer::Progress] { if let Some(n) = self.layers.get_mut(&l) { n.alpha = 1.0 } } } } }
    pub fn wipeout(&mut self, c: Crash) { self.line = Some((wiped(c), 0.0)) }
    pub fn announce(&mut self, s: &'static str) { self.line = Some((s, 0.0)) }
    pub fn open_settings(&mut self) { self.from = self.screen; self.waiting = None; self.go(Screen::Settings) }
    pub fn close_settings(&mut self) { self.waiting = None; self.go(self.from) }
    /// The ride stands still: paused, or changing settings from the pause menu.
    pub fn frozen(&self) -> bool { self.screen == Screen::Paused || (self.screen == Screen::Settings && self.from == Screen::Paused) }
    fn hot(&self, p: &Pointer, l: Layer) -> Touch { let over = p.at.is_some_and(|a| self.hits.iter().any(|h| h.2 == l && h.1.contains(a.x as f64, a.y as f64))); if !over { Touch::Idle } else if p.down { Touch::Down } else { Touch::Hover } }

    /// The button that was used this frame, if any.
    pub fn clicked(&mut self, p: &Pointer, save: &Save) -> Option<Click> {
        if self.screen == Screen::Settings {
            if self.waiting.is_some() { return None } let list = rows(self.page, save, None); let n = list.len(); let v = self.view;
            if p.up_key || p.down_key { self.focus = Some(match self.focus { None => if p.down_key { 0 } else { n - 1 }, Some(i) => (i + if p.down_key { 1 } else { n - 1 }) % n }) }
            if let Some(i) = self.focus { if p.left_key || p.right_key { return Some(Click::Nudge(i, if p.right_key { 1 } else { -1 })) } if p.enter || p.space { return Some(Click::Set(i, None)) } }
            if p.pressed { self.focus = None }
            if p.down && let Some(a) = p.at { for (i, row) in list.iter().enumerate() { let s = v.slider(i + 3); if row.1.is_some() && v.setting(i + 3).contains(a.x as f64, a.y as f64) && a.x as f64 > s.x - 14.0 { return Some(Click::Set(i, Some((((a.x as f64 - s.x) / s.w).clamp(0.0, 1.0) * 10.0).round() as u8))) } } }
        }
        if self.screen == Screen::Paused && (p.up_key || p.down_key) { self.focus = Some(match self.focus { None => if p.down_key { 0 } else { MENU.len() - 1 }, Some(i) => (i + if p.down_key { 1 } else { MENU.len() - 1 }) % MENU.len() }) }
        if self.screen == Screen::Stock { // rows of five
            let step = p.right_key as i32 - p.left_key as i32 + 5 * (p.down_key as i32 - p.up_key as i32); let first = self.first(); let n = (stock().len() - first).min(NEW) as i32;
            if step != 0 { self.chosen = first + ((self.chosen - first) as i32 + step).rem_euclid(n) as usize }
        }
        if self.screen == Screen::Skins { let n = WHEELS.len() as i32; let step = p.right_key as i32 - p.left_key as i32 + 2 * (p.down_key as i32 - p.up_key as i32); if step != 0 { return Some(Click::Wheel((save.wheel() as i32 + step).rem_euclid(n) as usize)) } }
        if p.pressed { self.focus = None } let go = p.enter || p.space;
        if go { match self.screen { Screen::Title => return Some(Click::Play), Screen::Win if self.since > 0.35 => return Some(Click::Again), Screen::Stock => return Some(Click::Stock(self.chosen)), Screen::Skins => return Some(Click::Back), Screen::Random if p.enter => return Some(Click::RideMap), Screen::Paused => match self.focus { Some(i) => return Some(MENU[i]), None if p.enter => return Some(Click::Resume), None => {} }, _ => {} } }
        if !p.released { return None } let a = p.at?; let hit = self.hits.iter().find(|h| h.1.contains(a.x as f64, a.y as f64))?.0; if self.screen == Screen::Win && self.since <= 0.35 { None } else { Some(hit) }
    }

    /// Draws whatever changed and moves the fades along. Pictures stay sRGB throughout, because that is the space the camera blends in.
    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, dt: f64, view: View, hud: &Hud, best: Option<f64>, save: &Save, online: &Online, p: &Pointer, images: &mut Assets<Image>, nodes: &mut Query<(&mut Node, &mut ImageNode, &mut Visibility)>) {
        let sound = !save.muted; self.since += dt; if self.view != view { self.view = view; self.drawn.clear() } let v = view; let s = self.screen; use Layer as L;
        self.hits = match s { Screen::Title => vec![(Click::Play, v.play(), L::Play), (Click::Maps, v.maps(false), L::Maps), (Click::Sound, v.corner(), L::Corner), (Click::Settings, v.gear(), L::Gear), (Click::Online(Board::Account), v.person(), L::Person), (Click::Skins, v.wheel(), L::Wheel)].into_iter().chain(self.news.iter().map(|_| (Click::Update, v.news(), L::News))).collect(), Screen::Online => { let live = online.rows().iter().enumerate().filter(|r| r.1.live).map(|r| r.0 + 3).collect::<Vec<_>>(); let mut h: Vec<_> = (0..online.tabs().len()).chain(live).chain(online.action().map(|_| 11)).map(|i| (Click::Sheet(i), v.setting(i), L::Setting(i))).collect(); h.push((Click::Back, v.setting(10), L::Setting(10))); h } Screen::Settings => { let list = rows(self.page, save, self.waiting); let mut h: Vec<_> = Page::ALL.iter().enumerate().map(|(i, p)| (Click::Page(*p), v.setting(i), L::Setting(i))).collect(); h.extend(list.iter().enumerate().filter(|r| r.1.1.is_none()).map(|(i, _)| (Click::Set(i, None), v.setting(i + 3), L::Setting(i + 3)))); h.push((Click::Back, v.setting(10), L::Setting(10))); if self.page == Page::Controls { h.push((Click::ResetControls, v.setting(11), L::Setting(11))) } h } Screen::Ride => vec![(Click::Pause, v.corner(), L::Corner)], Screen::Win => vec![(Click::Again, v.again(), L::Again), (Click::Maps, v.maps(true), L::Maps)], Screen::Stock => { let first = self.first(); let n = (stock().len() - first).min(NEW); (0..n).map(|i| (Click::Times(first + i), v.rank(i, place(online, first + i)), L::Rank(i))).chain((0..n).chain(NEW..NEW + 4).map(|i| (match i { 20 => Click::Random, 21 => Click::Back, 22 => Click::Online(Board::Maps), 23 => Click::Legacy, _ => Click::Stock(first + i) }, v.stock(i), L::Map(i)))).collect() }, Screen::Random => PICKS.iter().enumerate().map(|(i, m)| (*m, v.pick(i), L::Pick(i))).collect(), Screen::Paused => MENU.iter().enumerate().map(|(i, m)| (*m, v.menu_item(i), L::Item(i))).collect(), Screen::Skins => (0..8).map(|i| (if i < WHEELS.len() { Click::Wheel(i) } else { Click::Back }, v.skin(i), L::Skin(i))).collect(), Screen::Loading => vec![] };
        self.speed += (hud.speed.abs() - self.speed) * 0.25; if self.speed < 0.04 { self.speed = 0.0 } self.passed -= dt; if hud.checkpoint > self.cp { self.passed = 1.1 } self.cp = hud.checkpoint; if let Some(l) = &mut self.line { l.1 += dt } if self.line.is_some_and(|l| l.1 > 1.5) { self.line = None }
        // --- redraw only what looks different; the key says what the picture shows
        let mut jobs: Vec<(Layer, String)> = vec![];
        if s == Screen::Loading { jobs.push((L::Veil, "veil".into())); jobs.push((L::Progress, format!("{:.3}{}", self.progress.0, self.progress.1))) }
        if s == Screen::Title { jobs.push((L::Title, format!("{best:?} {} {:?}", self.map, save.settings.keys()))); jobs.push((L::Gear, format!("{:?}", self.hot(p, L::Gear)))); jobs.push((L::Person, format!("{:?} {:?}", online.name(), self.hot(p, L::Person)))); jobs.push((L::Wheel, format!("{:?}", self.hot(p, L::Wheel)))); if let Some(n) = &self.news { jobs.push((L::News, format!("{n} {:?}", self.hot(p, L::News)))) } jobs.push((L::Play, format!("{:?}", self.hot(p, L::Play)))) }
        if s == Screen::Ride || s == Screen::Paused { jobs.push((L::Plate, "plate".into())); jobs.push((L::Digits, format!("{} {} {}", cheese_ui::time(hud.time), (self.speed * 10.0).round(), self.passed > 0.0))); jobs.push((L::Hand, format!("{:.3}", hud.lean / cheese_core::physics::LIMIT))) }
        if s == Screen::Title || s == Screen::Win { jobs.push((L::Maps, format!("{} {:?}", s == Screen::Win, self.hot(p, L::Maps)))) }
        if s == Screen::Stock { let first = self.first(); jobs.push((L::Shelf, format!("shelf {first}"))); for i in (0..24).rev() { let at = if i < NEW { place(online, first + i) } else { None }; if i < NEW && first + i >= stock().len() { self.drawn.remove(&L::Map(i)); self.drawn.remove(&L::Rank(i)); continue } jobs.push((L::Map(i), format!("{first} {:?} {} {:?} {at:?}", self.over(p, i), self.marked(i), self.bests.get(first + i)))); if i < NEW { jobs.push((L::Rank(i), format!("{first} {at:?} {:?}", self.hot(p, L::Rank(i))))) } } }
        if s == Screen::Skins { jobs.push((L::Rack, "rack".into())); for i in 0..8 { jobs.push((L::Skin(i), format!("{} {:?}", save.wheel() == i, self.hot(p, L::Skin(i))))) } }
        if s == Screen::Random { jobs.push((L::Choose, "choose".into())); for i in 0..PICKS.len() { let c = &self.chooser; let what = match i { 0..=2 => (c.difficulty as usize == i).to_string(), 3 => c.seed.clone(), _ => String::new() }; jobs.push((L::Pick(i), format!("{what} {:?}", self.hot(p, L::Pick(i))))) } }
        if let Some((c, _)) = self.line { jobs.push((L::Line, c.into())) } if let Some(f) = self.fps { jobs.push((L::Fps, f.to_string())) }
        if s == Screen::Online {
            jobs.push((L::Board, format!("{} {}", online.title(), online.hint()))); let list = online.rows(); let action = online.action();
            for i in 0..12 { let used = match i { 0..3 => i < online.tabs().len(), 10 => true, 11 => action.is_some(), _ => i - 3 < list.len() }; if used { jobs.push((L::Setting(i), format!("online {} {} {} {:?} {} {:?} {:?}", online.title(), online.tab(), online.tab_label(i), self.hot(p, L::Setting(i)), online.focus() + 3 == i, list.get(i.wrapping_sub(3)).map(|r| (&r.label, &r.value)), action))) } else { self.drawn.remove(&L::Setting(i)); } }
        }
        if s == Screen::Settings {
            jobs.push((L::Board, format!("{:?} {}", self.page, self.waiting.is_some()))); let list = rows(self.page, save, self.waiting); let used = |i: usize| i < 3 + list.len() || i == 10 || (i == 11 && self.page == Page::Controls);
            for i in 0..12 { if used(i) { jobs.push((L::Setting(i), format!("{:?} {:?} {} {:?}", self.page, self.hot(p, L::Setting(i)), i >= 3 && self.focus == Some(i - 3), i.checked_sub(3).and_then(|k| list.get(k))))) } else { self.drawn.remove(&L::Setting(i)); } }
        }
        if s == Screen::Paused { jobs.push((L::Pause, self.map.clone())); for i in 0..MENU.len() { let hot = self.hot(p, L::Item(i)); jobs.push((L::Item(i), format!("{hot:?} {}", self.focus == Some(i)))) } }
        if s == Screen::Win { let r = &self.result; jobs.push((L::Card, format!("{} {} {} {} {:?}", r.time, r.best, r.falls, self.map, self.place))); jobs.push((L::Again, format!("{:?}", self.hot(p, L::Again)))) }
        if s == Screen::Title || s == Screen::Ride { jobs.push((L::Corner, format!("{} {sound} {:?}", s == Screen::Ride, self.hot(p, L::Corner)))) }
        let mut cards = 0; // a few per frame, so opening the maps does not stutter
        for (l, key) in jobs { if self.drawn.get(&l) == Some(&key) { continue } if matches!(l, L::Map(_) | L::Skin(_)) { cards += 1; if cards > 4 { continue } } let art = self.art(l, hud, best, save, online, p); self.drawn.insert(l, key); let Art { x, y, w, h, px, rgba } = art; let shown = self.layers.get_mut(&l).expect("every layer exists"); shown.at = Vec2::new(x as f32, y as f32); shown.size = Vec2::new(w as f32, h as f32);
            if let Ok((_, mut node, _)) = nodes.get_mut(shown.entity) { let old = std::mem::replace(&mut node.image, images.add(Image::new(Extent3d { width: px[0], height: px[1], depth_or_array_layers: 1 }, TextureDimension::D2, rgba, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD))); images.remove(&old); } }
        // --- fades and slides
        let ease = |a: &mut f32, to: f32, secs: f64| { let step = (dt / secs) as f32; *a = if to > *a { (*a + step).min(to) } else { (*a - step).max(to) } }; let on = s == Screen::Ride; self.slide[0] += ((if on { 0.0 } else { -12.0 }) - self.slide[0]) * (1.0 - (-dt / 0.09).exp()) as f32; if s == Screen::Win { self.slide[1] *= (-dt / 0.1).exp() as f32 }
        let after = |wait: f64, a: f32, to: f32| if self.since < wait { a } else { to };
        for l in self.order.clone() { let mut n = self.layers[&l]; let (want, secs) = match l {
                L::Veil | L::Progress => ((s == Screen::Loading) as u8 as f32, if l == L::Veil { 1.1 } else { 0.3 }), L::Title => ((s == Screen::Title) as u8 as f32, 0.45), L::Maps => (matches!(s, Screen::Title | Screen::Win) as u8 as f32, 0.45), L::Shelf | L::Map(_) | L::Rank(_) => ((s == Screen::Stock) as u8 as f32, if s == Screen::Stock { 0.14 } else { 0.3 }), L::Rack | L::Skin(_) => ((s == Screen::Skins) as u8 as f32, if s == Screen::Skins { 0.14 } else { 0.3 }), L::Choose | L::Pick(_) => ((s == Screen::Random) as u8 as f32, if s == Screen::Random { 0.14 } else { 0.4 }), L::Play => (after(0.25, n.alpha.min(if s == Screen::Title { 1.0 } else { 0.0 }), (s == Screen::Title) as u8 as f32), 0.45),
                L::Plate | L::Digits | L::Hand => (on as u8 as f32, 0.25), L::Pause | L::Item(_) => ((s == Screen::Paused) as u8 as f32, if s == Screen::Paused { 0.14 } else { 0.4 }), L::Card | L::Again => ((s == Screen::Win) as u8 as f32, 0.45), L::Gear | L::Person | L::Wheel | L::News => ((s == Screen::Title) as u8 as f32, 0.001), L::Board | L::Setting(_) => (matches!(s, Screen::Settings | Screen::Online) as u8 as f32, if matches!(s, Screen::Settings | Screen::Online) { 0.14 } else { 0.25 }), L::Fps => (self.fps.is_some() as u8 as f32, 0.001), L::Corner => (matches!(s, Screen::Title | Screen::Ride) as u8 as f32, 0.001),
                L::Line => (self.line.map_or(0.0, |(_, t)| { let k = t / 1.5; (if k < 0.09 { k / 0.09 } else if k < 0.72 { 1.0 } else { 1.0 - (k - 0.72) / 0.28 }) as f32 }), 0.001) };
            ease(&mut n.alpha, want, secs); self.layers.insert(l, n); let dy = match l { L::Plate | L::Digits | L::Hand => self.slide[0], L::Card | L::Again => self.slide[1], L::Line => self.line.map_or(0.0, |(_, t)| 6.0 * (1.0 - t / 0.135).max(0.0) as f32), _ => 0.0 };
            let Ok((mut node, mut image, mut vis)) = nodes.get_mut(n.entity) else { continue }; let show = if n.alpha > 0.0 && self.drawn.contains_key(&l) { Visibility::Inherited } else { Visibility::Hidden }; if *vis != show { *vis = show } if show == Visibility::Hidden { continue }
            node.left = Val::Px(n.at.x); node.top = Val::Px(n.at.y + dy); node.width = Val::Px(n.size.x); node.height = Val::Px(n.size.y); image.color = Color::WHITE.with_alpha(n.alpha); }
    }
    fn art(&self, l: Layer, hud: &Hud, best: Option<f64>, save: &Save, online: &Online, p: &Pointer) -> Art {
        let sound = !save.muted;
        let (u, v) = (&self.ui, self.view); use Layer as L; match l {
            L::Title => u.title(v, &self.map, best, &std::array::from_fn(|i| save.settings.key_label(i))), L::Gear => u.gear(v, self.hot(p, l)), L::Fps => u.counter(v, &format!("{} fps", self.fps.unwrap_or(0))),
            L::News => u.news(v, self.news.as_deref().unwrap_or(""), self.hot(p, l)), L::Wheel => u.wheel(v, "Skins", self.hot(p, l)), L::Rack => u.skins(v), L::Skin(i) => match self.pictures.get(i) { Some(q) => u.skin(v, i, WHEELS[i].1, q, [q.width(), q.height()], save.wheel() == i, self.hot(p, l)), None => u.skin_back(v, self.hot(p, l)) }, L::Person => u.person(v, online.name().unwrap_or("Log in"), self.hot(p, l)), L::Board if self.screen == Screen::Online => u.settings(v, online.title(), &online.hint()),
            L::Setting(i) if self.screen == Screen::Online => match i { 0..3 => u.block(v, v.setting(i), if i == online.tab() { Look::Cheese } else { Look::Blue }, Icon::None, online.tab_label(i), "", self.hot(p, l), false), 10 => u.setting_button(v, i, false, self.hot(p, l), false), 11 => { let (look, icon, label) = online.action().unwrap_or((Look::Blue, Icon::None, "")); u.block(v, v.setting(i), look, icon, label, "", self.hot(p, l), false) } _ => { let (label, value) = online.rows().into_iter().nth(i - 3).map_or(Default::default(), |r| (r.label, r.value)); u.setting_row(v, i, &label, None, &value, false, self.hot(p, l), online.focus() + 3 == i) } },
            L::Board => u.settings(v, "Settings", match (self.page, self.waiting.is_some()) { (_, true) => "Press the new key, or Escape to keep the old one.", (Page::Controls, _) => "Click a row, then press a key. The arrow keys always work too, and so does a gamepad.", (Page::Audio, _) => "Drag the sliders, or use the arrow keys.", _ => "Click a row to change it." }),
            L::Setting(i) => match i.checked_sub(3).and_then(|k| rows(self.page, save, self.waiting).into_iter().nth(k)) { Some((label, level, value)) => u.setting_row(v, i, label, level.map(|k| k as f64 / 10.0), &value, self.waiting == Some(i - 3), self.hot(p, l), self.focus == Some(i - 3)), None => u.setting_button(v, i, i == self.page as usize, self.hot(p, l), false) }, L::Maps => u.maps(v, self.screen == Screen::Win, self.hot(p, l)), L::Shelf => u.stock(v, self.first() > 0), L::Map(i) => match stock().get(self.first() + i).filter(|_| i < NEW) { Some(m) => u.card(v, i, &m.name, m.difficulty as usize, m.mood as usize, m.plan.name(), &m.path, self.bests[self.first() + i], place(online, self.first() + i), self.over(p, i), self.marked(i)), None => u.stock_button(v, i, self.first() > 0, self.hot(p, l)) }, L::Rank(i) => u.rank(v, i, place(online, self.first() + i), self.hot(p, l)), L::Choose => u.choose(v), L::Pick(i) => u.pick(v, i, self.chooser.difficulty as usize, &self.chooser.seed, self.hot(p, l)), L::Play => u.play(v, self.hot(p, l)), L::Plate => u.board(v).plate(u), L::Digits => u.board(v).digits(u, hud.time, (self.speed * 10.0).round() as u32, self.passed > 0.0), L::Hand => u.board(v).hand(u, hud.lean / cheese_core::physics::LIMIT), L::Line => u.line(v, self.line.expect("a line is showing").0),
            L::Pause => u.paused(v, &self.map), L::Item(i) => u.menu_item(v, i, self.hot(p, l), self.focus == Some(i)), L::Card => u.win(v, &self.map, self.result.time, self.result.best, self.result.falls, self.place), L::Again => u.again(v, self.hot(p, l)), L::Corner => u.corner(v, if self.screen == Screen::Ride { Icon::Pause } else { Icon::Sound(sound) }, self.hot(p, l)), L::Veil => u.veil(v), L::Progress => u.progress(v, self.progress.0, &self.progress.1),
        }
    }
}

#[cfg(test)] mod tests { use super::*;
    #[test] fn typing_a_code() {
        let mut c = Chooser::default(); for k in "hard-k7 qf!2m".chars() { c.type_key(k) } assert_eq!(c.code().unwrap().to_string(), "HARD-K7QF2M");
        for k in "ABCDEFGHIJKL".chars() { c.type_key(k) } assert_eq!(c.seed.len(), SEED_MAX); c.type_key('-'); assert_eq!(c.seed.len(), SEED_MAX); c.seed.clear(); assert!(c.code().is_none()); c.roll(); assert_eq!(c.code().unwrap().seed().len(), 6);
    }
}
