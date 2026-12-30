//! Cheese Wheelie for the desktop: Bevy provides the window, input and UI; the game, sound and renderer are our own.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod game; mod input; mod mixer; mod online; mod particles; mod save; mod screens; mod settings; mod tumble; mod update;
use bevy::{core_pipeline::schedule::{Core2d, Core2dSystems}, input::{gamepad::Gamepad, keyboard::{Key, KeyboardInput}}, prelude::*, render::{Extract, ExtractSchedule, RenderApp, renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery}, view::ViewTarget}, window::{MonitorSelection, PresentMode, PrimaryWindow, WindowFocused, WindowMode, WindowResolution}};
use cheese_core::{generate::MapCode, level::Level, physics::Thrill}; use cheese_render::{Course, Frame, Renderer, Tier}; use game::{Game, Notice, Phase}; use input::Controls; use online::{Act, Online, assets, stock}; use mixer::{Audio, Now, Sounds}; use save::Save; use screens::{Click, Hud, Pointer, Screen, Screens}; use std::{path::PathBuf, sync::{Arc, Mutex, mpsc}};

/// The renderer is built on a loading thread and used by Bevy's render world.
#[derive(Resource, Clone, Default)] struct Shared(Arc<Mutex<Option<Renderer>>>);
#[derive(Resource, Clone, Default)] struct Picture { frame: Option<Frame>, /// goes up with every new frame, so an unchanged one is not drawn again
    number: u64 }
enum Loaded { Progress(f64, String), Game(Box<Game>), Sounds(Box<Sounds>), Renderer, /// the renderer has switched to this map
    Map(Option<MapCode>, Arc<Level>), /// it could not be downloaded
    NoMap(&'static str) }
struct App_ { screens: Screens, controls: Controls, save: Save, online: Online, update: update::Update, game: Option<Box<Game>>, audio: Option<Audio>, load: mpsc::Receiver<Loaded>, ready: bool, /// None until the maps are ready
    map: Option<MapCode>, switching: bool, /// where to go once loading is done
    then: Screen, /// frames and seconds since the counter was last shown
    count: (u32, f64), /// milliseconds of game logic per frame, for the demo report
    cost: Vec<f64>, /// the same for the menus and the riding display
    ui_cost: Vec<f64>, /// a button pressed by the demo
    demo_click: Option<Click> }

/// A plain message box: at this point there is no window to draw in.
#[cfg(windows)] fn tell(text: &str) {
    #[link(name = "user32")] unsafe extern "system" { fn MessageBoxW(owner: *const u8, text: *const u16, title: *const u16, kind: u32) -> i32; }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>(); let (text, title) = (wide(text), wide("Cheese Wheelie"));
    unsafe { MessageBoxW(std::ptr::null(), text.as_ptr(), title.as_ptr(), 0x10) }; // SAFETY: both strings end in zero and outlive the call
}
#[cfg(not(windows))] fn tell(text: &str) { eprintln!("{text}") }

/// The self-playing test: it never shows a window, takes the focus or makes a sound.
fn testing() -> bool { std::env::args().any(|a| a == "--demo") }

/// Puts the window settings into effect.
fn dress(w: &mut Window, s: &settings::Settings) {
    let args: Vec<String> = std::env::args().collect(); let asked = |n: &str| args.iter().any(|a| a == n);
    w.mode = if asked("--full") || (s.fullscreen && !testing()) { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    w.present_mode = if s.vsync && !asked("--no-vsync") { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync }; w.desired_maximum_frame_latency = std::num::NonZeroU32::new(if s.low_latency { 1 } else { 2 });
}

/// Shipped games have no console, so a stop would go unnoticed: say it, and keep a note of where it happened.
fn watch_for_stops() {
    let usual = std::panic::take_hook(); std::panic::set_hook(Box::new(move |why| {
        usual(why); let note = online::cache().ok().map(|d| d.join("crash.txt")); if let Some(p) = &note { let _ = std::fs::create_dir_all(p.parent().expect("a file has a folder")).and_then(|_| std::fs::write(p, format!("Cheese Wheelie {}\n{why}\n", env!("CARGO_PKG_VERSION")))); }
        static TOLD: std::sync::Once = std::sync::Once::new(); if !testing() { TOLD.call_once(|| tell(&format!("Cheese Wheelie ran into a problem. If it closes, please start it again.\n\nA note of what happened is in {}", note.map_or("no file".into(), |p| p.display().to_string())))) }
    }))
}

fn main() {
    watch_for_stops();
    if let Err(why) = bevy::tasks::block_on(cheese_render::needs::check()) { tell(&format!("Cheese Wheelie can't start on this computer.\n\n{why}\n\nUpdating the graphics driver may help.")); std::process::exit(1) }
    let shared = Shared::default(); let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some({ let mut w = Window { title: "Cheese Wheelie".into(), visible: !testing(), focused: !testing(), skip_taskbar: testing(), resolution: WindowResolution::new(1280, 720), resize_constraints: WindowResizeConstraints { min_width: 800.0, min_height: 480.0, ..default() }, ..default() }; dress(&mut w, &Save::load().settings); w }), ..default() }));
    app.insert_resource(ClearColor(Color::srgb_u8(0x1c, 0x4f, 0x86))).insert_resource(shared.clone()).init_resource::<Picture>().add_systems(Startup, setup).add_systems(Update, run);
    if testing() { app.add_systems(Update, demo::drive.before(run)); }
    app.sub_app_mut(RenderApp).insert_resource(shared).init_resource::<Picture>().add_systems(ExtractSchedule, |main: Extract<Res<Picture>>, mut p: ResMut<Picture>| *p = main.clone()).add_systems(Core2d, draw.after(Core2dSystems::MainPass).before(Core2dSystems::EarlyPostProcess));
    app.run();
}
fn draw(view: ViewQuery<&ViewTarget>, shared: Res<Shared>, pic: Res<Picture>, queue: Res<RenderQueue>, mut last: Local<u64>, mut ctx: RenderContext) {
    let Some(frame) = &pic.frame else { return }; let mut lock = shared.0.lock().expect("renderer lock"); let Some(r) = lock.as_mut() else { return }; let target = view.into_inner(); let size = target.main_texture().size(); let d = ctx.render_device().wgpu_device().clone();
    r.render(&d, &queue, ctx.command_encoder(), target.get_unsampled_color_attachment().view, (size.width, size.height), frame, *last == pic.number); *last = pic.number;
}
#[allow(clippy::too_many_arguments)]
fn load_renderer(d: RenderDevice, q: RenderQueue, tier: Tier, level: Arc<Level>, wheel: usize, shared: Shared, tx: mpsc::Sender<Loaded>) {
    *shared.0.lock().expect("renderer lock") = None; // a closed channel means the window is gone
    std::thread::spawn(move || { let step = |p: f32| { let _ = tx.send(Loaded::Progress(0.1 + 0.85 * p as f64, if p < 0.5 { "Hanging the decks" } else if p < 0.7 { "Waking the mouse" } else if p < 0.85 { "Ripening the cheese" } else { "Lighting the sky" }.into()));  }; let mut r = Renderer::new(d.wgpu_device(), &q, &assets(), tier, bevy::render::render_resource::TextureFormat::Rgba8Unorm, level, &step); if wheel > 0 { r.set_wheel(d.wgpu_device(), &q, cheese_render::Wheel::load(&assets(), wheel)) } *shared.0.lock().expect("renderer lock") = Some(r); let _ = tx.send(Loaded::Renderer); });
}
/// Builds a map off to the side, so the picture never stalls.
fn load_map(d: RenderDevice, map: Option<MapCode>, shared: Shared, tx: mpsc::Sender<Loaded>) {
    std::thread::spawn(move || { let level = match online::level(map.as_ref()) { Ok(l) => l, Err(e) => { let _ = tx.send(Loaded::NoMap(e)); return } }; let course = Course::new(level.clone()); if let Some(r) = shared.0.lock().expect("renderer lock").as_mut() { r.set_course(d.wgpu_device(), course) } let _ = tx.send(Loaded::Map(map, level)); });
}
/// Decodes a wheel off to the side as well. Only the last one asked for is shown, however fast the button is clicked.
fn load_wheel(d: RenderDevice, q: RenderQueue, i: usize, shared: Shared) {
    use std::sync::atomic::{AtomicUsize, Ordering}; static LAST: AtomicUsize = AtomicUsize::new(0); let turn = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || { let w = cheese_render::Wheel::load(&assets(), i); if let Some(r) = shared.0.lock().expect("renderer lock").as_mut() && LAST.load(Ordering::Relaxed) == turn { r.set_wheel(d.wgpu_device(), &q, w) } });
}
fn setup(world: &mut World) {
    let save = Save::load(); let (tx, load) = mpsc::channel(); let (d, q, shared) = (world.resource::<RenderDevice>().clone(), world.resource::<RenderQueue>().clone(), world.resource::<Shared>().clone()); let (tier, wheel, t2) = (save.tier(), save.wheel(), tx.clone());
    std::thread::spawn(move || { online::prepare(&|p, s| { let _ = tx.send(Loaded::Progress(p, s.into())); }); let first = online::level(stock()[0].code.as_ref()).expect("the maps are ready"); load_renderer(d, q, tier, first.clone(), wheel, shared, tx.clone()); let model = std::fs::read(assets().join("mouse/mouse.gltf.json")).expect("the files are ready"); let _ = tx.send(Loaded::Game(Box::new(Game::new(&model, first, None)))); }); std::thread::spawn(move || { let _ = t2.send(Loaded::Sounds(Box::new(Sounds::build()))); });
    let ui = cheese_ui::Ui::new(include_bytes!("../assets/fonts/sansitaone-SansitaOne.ttf").to_vec(), include_bytes!("../assets/fonts/signika-500.ttf").to_vec(), include_bytes!("../assets/fonts/signika-600.ttf").to_vec()); let mut commands = world.commands(); commands.spawn((Camera2d, Msaa::Off, bevy::camera::CompositingSpace::Srgb)); let screens = Screens::new(ui, &mut commands); world.flush(); // sRGB blending is how browsers mix menus
    world.insert_non_send(App_ { screens, controls: Controls::default(), save, online: Online::load(), update: if cfg!(debug_assertions) && std::env::var_os("CHEESE_UPDATES").is_none() { Default::default() } else { update::Update::look() }, game: None, audio: None, load, ready: false, map: None, switching: false, then: Screen::Title, count: (0, 0.0), cost: vec![], ui_cost: vec![], demo_click: None });
}

#[allow(clippy::too_many_arguments)]
fn run(mut a: NonSendMut<App_>, time: Res<Time<Real>>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, pads: Query<&Gamepad>, mut focus: MessageReader<WindowFocused>, mut typed: MessageReader<KeyboardInput>, mut window: Single<&mut Window, With<PrimaryWindow>>, mut pic: ResMut<Picture>, mut images: ResMut<Assets<Image>>, mut nodes: Query<(&mut Node, &mut ImageNode, &mut Visibility)>, gpu: (Res<RenderDevice>, Res<RenderQueue>, Res<Shared>), mut exit: MessageWriter<AppExit>) {
    let a = &mut *a; let raw = time.delta_secs_f64(); let dt = raw.min(0.05); let (w, h) = (window.width() as f64, window.height() as f64);
    if keys.just_pressed(KeyCode::F11) { a.save.settings.fullscreen = window.mode == WindowMode::Windowed; dress(&mut window, &a.save.settings); a.save.store() }
    if focus.read().any(|f| !f.focused) { a.controls.release() } if w < 1.0 || h < 1.0 { if a.screens.screen() == Screen::Ride { a.screens.go(Screen::Paused) } return } // minimised
    // --- loading
    while let Ok(m) = a.load.try_recv() { match m { Loaded::Progress(p, s) => a.screens.progress = (p, s), Loaded::Game(mut g) => { a.map = online::stock()[0].code.clone(); a.screens.map = online::code_of(a.map.as_ref()); g.best = a.save.best(a.map.as_ref()); a.game = Some(g) } Loaded::Sounds(s) => a.audio = Audio::start(*s, a.save.muted || testing(), a.save.settings.volumes()), Loaded::Renderer => a.ready = true,
        Loaded::NoMap(why) => { a.switching = false; a.screens.announce(why) }
        Loaded::Map(map, level) => { a.switching = false; let level_name = level.plan.name(); a.screens.map = online::code_of(map.as_ref()); if let Some(g) = &mut a.game { let level = level.clone(); g.set_level(level, a.save.best(map.as_ref())); g.play() } a.screens.announce(level_name); a.map = map; a.controls.release(); a.screens.go(Screen::Ride) } } }
    if a.screens.screen() == Screen::Loading && a.ready && a.game.is_some() { a.screens.progress = (1.0, "Ready".into()); if let (true, Some(g)) = (a.then == Screen::Settings, &a.game) { pic.frame = Some(g.frame(a.save.tier())); pic.number += 1 } a.screens.go(std::mem::replace(&mut a.then, Screen::Title)) }
    // --- buttons and keys
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::AltLeft, KeyCode::AltRight, KeyCode::SuperLeft, KeyCode::SuperRight]); let k = |c| !ctrl && keys.just_pressed(c); let left = MouseButton::Left;
    let p = Pointer { at: window.cursor_position(), pressed: mouse.just_pressed(left), released: mouse.just_released(left), down: mouse.pressed(left), up_key: k(KeyCode::ArrowUp), down_key: k(KeyCode::ArrowDown), left_key: k(KeyCode::ArrowLeft), right_key: k(KeyCode::ArrowRight), enter: k(KeyCode::Enter), space: k(KeyCode::Space) }; let screen = a.screens.screen(); let mut click = a.screens.clicked(&p, &a.save);
    let keys_typed: Vec<Key> = typed.read().filter(|k| k.state.is_pressed()).map(|k| k.logical_key.clone()).collect();
    a.online.poll(); if a.update.poll() { a.save.store(); exit.write(AppExit::Success); return } a.screens.news = a.update.label(); let mut act = None;
    // the times on this computer go to the first account that logs in here, and its times from elsewhere come back
    if online::ready() && let Some(name) = a.online.logged_in() { let mine = a.save.belongs_to(&name); a.save.store(); let times = if mine { stock().iter().filter_map(|m| Some((online::code_of(m.code.as_ref()), online::millis(a.save.best(m.code.as_ref())?)))).collect() } else { vec![] }; a.online.send(times) }
    if let Some(mine) = a.online.received() && let Some(name) = a.online.name().map(String::from) && a.save.belongs_to(&name) {
        for m in stock() { let Some(t) = mine.iter().find(|t| t.code == online::code_of(m.code.as_ref())) else { continue }; let t = t.ms as f64 / 1e3; if a.save.best(m.code.as_ref()).is_none_or(|b| t < b - 0.002) { a.save.set_best(m.code.as_ref(), t); if a.map == m.code && let Some(g) = &mut a.game { g.best = Some(t) } } } a.save.store(); a.screens.bests = stock().iter().map(|m| a.save.best(m.code.as_ref())).collect()
    }
    a.screens.place = if online::ready() && online::official(a.map.as_ref()) { a.online.place(a.map.as_ref()).map(|m| m.rank) } else { None };
    if screen == Screen::Online && !ctrl { for k in &keys_typed { match k { Key::Character(s) => s.chars().for_each(|c| a.online.type_key(c)), Key::Space => a.online.type_key(' '), Key::Backspace => a.online.erase(), Key::Delete => a.online.remove(), Key::Enter => act = a.online.enter(), Key::Tab | Key::ArrowDown => a.online.step(1), Key::ArrowUp => a.online.step(-1), Key::ArrowLeft => a.online.turn(-1), Key::ArrowRight => a.online.turn(1), _ => {} } } } else if screen == Screen::Random && !ctrl { let c = &mut a.screens.chooser; for k in keys_typed { match k { Key::Character(s) => s.chars().for_each(|k| c.type_key(k)), Key::Backspace => { c.seed.pop(); } _ => {} } } if k(KeyCode::Tab) { click = Some(Click::Roll) } } else if k(KeyCode::Tab) { click = match screen { Screen::Title => Some(Click::Maps), Screen::Stock => Some(Click::Random), _ => click } }
    a.controls.read(raw, &keys, &pads, screen == Screen::Ride, a.save.settings.keys(), a.save.settings.steer()); let start = std::mem::take(&mut a.controls.pause); if (k(KeyCode::KeyP) && !matches!(screen, Screen::Random | Screen::Settings | Screen::Online)) || k(KeyCode::Escape) || start { click = match screen { Screen::Stock | Screen::Random | Screen::Settings | Screen::Online | Screen::Skins => Some(Click::Back), Screen::Ride => Some(Click::Pause), Screen::Paused => Some(Click::Resume), _ => None } } if k(KeyCode::KeyM) && !matches!(screen, Screen::Random | Screen::Online) { click = Some(Click::Sound) }
    if let Some(action) = a.screens.waiting { click = None; if keys.just_pressed(KeyCode::Escape) { a.screens.waiting = None } else if let Some(&key) = keys.get_just_pressed().find(|k| a.save.settings.clone().bind(action, **k)) { a.save.settings.bind(action, key); a.save.store(); a.screens.waiting = None } }
    click = click.or(a.demo_click.take()); if a.switching { click = None } let mut switch = None;
    let mut next = Effect::default(); let from = screen;
    if let (Some(c), Some(g)) = (click, &mut a.game) {
        let to = match c {
            Click::Maps => { g.leave(); if let Some(i) = stock().iter().position(|m| m.code == a.map) { a.screens.chosen = i } a.screens.bests = stock().iter().map(|m| a.save.best(m.code.as_ref())).collect(); Some(Screen::Stock) } Click::Back => if screen == Screen::Skins { g.rig.shot(cheese_core::camera::TITLE, 3.2); Some(Screen::Title) } else if screen == Screen::Settings { a.save.store(); a.screens.close_settings(); None } else if screen == Screen::Online { let b = a.online.board; if b == online::Board::Times { a.screens.chosen = a.online.shown() } a.online.leave(); Some(if b == online::Board::Account { Screen::Title } else { Screen::Stock }) } else { Some(if screen == Screen::Random { Screen::Stock } else { Screen::Title }) },
            Click::Online(b) => { a.online.open(b, a.map.as_ref()); Some(Screen::Online) } Click::Sheet(i) => { act = a.online.click(i); None } Click::Times(i) => { a.online.open_times(i); Some(Screen::Online) }
            Click::Skins => { if a.screens.pictures.is_empty() { a.screens.pictures = (0..cheese_render::WHEELS.len()).map(|i| cheese_render::Wheel::card(&assets(), i)).collect() } g.rig.shot(cheese_core::camera::WHEEL, 3.2); Some(Screen::Skins) }
            Click::Wheel(i) => { a.save.set_wheel(i); a.save.store(); load_wheel(gpu.0.clone(), gpu.1.clone(), a.save.wheel(), gpu.2.clone()); None }
            Click::Update => { a.update.click(); None } Click::Settings => { a.screens.open_settings(); None } Click::Page(p) => { a.screens.page = p; None } Click::ResetControls => { a.save.settings.reset_controls(); a.save.store(); None }
            Click::Set(row, to) => { adjust(a.screens.page, row, to.map(Change::To).unwrap_or(Change::Next), &mut a.save, &mut a.screens.waiting, &mut next); None } Click::Nudge(row, by) => { adjust(a.screens.page, row, Change::By(by), &mut a.save, &mut a.screens.waiting, &mut next); None } Click::Seed => None,
            Click::Random => { if a.screens.chooser.seed.is_empty() { a.screens.chooser.roll() } Some(Screen::Random) } Click::Stock(i) => { switch = Some(stock()[i].code.clone()); None }
            Click::Level(d) => { a.screens.chooser.difficulty = d; None } Click::Roll => { a.screens.chooser.roll(); None } Click::RideMap => { switch = a.screens.chooser.code().map(Some); None }
            Click::Play => { g.play(); a.screens.announce(g.ride.level.plan.name()); Some(Screen::Ride) } Click::Again | Click::Restart => { g.restart(); Some(Screen::Ride) } Click::Retry => { g.respawn(); Some(Screen::Ride) } Click::Resume => Some(Screen::Ride), Click::Pause => Some(Screen::Paused),
            Click::Sound => { a.save.muted = !a.save.muted; if let Some(s) = &a.audio { s.mute(a.save.muted) } a.save.store(); None }
            Click::Quality => { a.save.next_quality(); next.detail = true; None } };
        if let Some(s) = to { a.controls.release(); a.screens.go(s) }
        if next.detail { a.save.store(); let (tx, rx) = mpsc::channel(); a.load = rx; a.ready = false; pic.frame = None; load_renderer(gpu.0.clone(), gpu.1.clone(), a.save.tier(), g.ride.level.clone(), a.save.wheel(), gpu.2.clone(), tx); if from == Screen::Settings { a.then = Screen::Settings } else { g.leave() } a.screens.progress = (0.1, "Warming up".into()); a.screens.go(Screen::Loading) }
        if next.window { dress(&mut window, &a.save.settings) } if let (true, Some(s)) = (next.sound, &a.audio) { s.mute(a.save.muted || testing()); s.volume(a.save.settings.volumes()) } g.shaking = a.save.settings.shake;
    }
    match act { Some(Act::Ride(c)) if !a.switching => switch = Some(Some(c)), Some(Act::Stock(i)) if !a.switching => switch = Some(stock()[i].code.clone()), Some(Act::Account) => a.online.open(online::Board::Account, None), _ => {} }
    a.count.0 += 1; a.count.1 += raw; if !a.save.settings.fps { a.screens.fps = None } else if a.count.1 >= 0.5 { a.screens.fps = Some((a.count.0 as f64 / a.count.1).round() as u32); a.count = (0, 0.0) }
    if let Some(map) = switch { let (tx, rx) = mpsc::channel(); a.load = rx; a.switching = true; load_map(gpu.0.clone(), map, gpu.2.clone(), tx) }
    // --- the game itself
    let screen = a.screens.screen(); let sf = window.scale_factor(); let mut hud = Hud { time: 0.0, speed: 0.0, lean: 0.0, checkpoint: 0, boost: (0.0, false) };
    if let Some(g) = &mut a.game { if a.ready {
        if !a.screens.frozen() && screen != Screen::Loading {
            let begun = std::time::Instant::now();
            let (back, over) = (std::mem::take(&mut a.controls.restart), std::mem::take(&mut a.controls.over)); if matches!(g.phase, Phase::Ride | Phase::Fall) { if over { g.restart() } else if back { g.respawn() } }
            if g.update(dt, a.controls.input(), w / h) { a.controls.jump_used() }
            for n in g.notices.drain(..) { match n { Notice::Thrill(k) => a.screens.announce(match k { Thrill::Close => "Close one!", Thrill::Save => "Nice save!", Thrill::Landing => "Clean landing!" }), Notice::Wipeout(c) => a.screens.wipeout(c), Notice::NewBest(t) => { a.save.set_best(a.map.as_ref(), t); a.save.store() } Notice::Finished { time, best, falls } => { if online::official(a.map.as_ref()) { a.online.send(vec![(online::code_of(a.map.as_ref()), online::millis(time))]) } a.screens.result = screens::Result { time, best, falls }; a.screens.go(Screen::Win) } } }
            if let Some(s) = &mut a.audio { for c in g.cues.drain(..) { s.play(c) } let r = &g.ride; let riding = g.phase == Phase::Ride; s.update(dt, Now { speed: r.v, mat: r.surface, grounded: riding && r.grounded, panic: if riding { r.panic() } else { 0.0 }, lean: r.lean, riding, falling: g.phase == Phase::Fall, wind: g.wind() }) } g.cues.clear();
            pic.frame = Some(g.frame(a.save.tier())); pic.number += 1; if a.cost.len() < 5000 { a.cost.push(begun.elapsed().as_secs_f64() * 1e3) }
        }
        hud = Hud { time: g.time, speed: g.ride.wx.hypot(g.ride.wz), lean: g.ride.lean, checkpoint: g.cp, boost: (g.ride.boost, g.ride.boosting) };
    } }
    let begun = std::time::Instant::now(); a.screens.update(raw.min(0.1), cheese_ui::View { w, h, scale: sf as f64 }, &hud, a.save.best(a.map.as_ref()), &a.save, &a.online, &p, &mut images, &mut nodes); if screen == Screen::Ride && a.ui_cost.len() < 5000 { a.ui_cost.push(begun.elapsed().as_secs_f64() * 1e3) }
}

#[derive(Clone, Copy)] enum Change { Next, To(u8), By(i8) }
/// What else has to happen after a setting changed.
#[derive(Default)] struct Effect { window: bool, sound: bool, detail: bool }
fn adjust(page: settings::Page, row: usize, c: Change, save: &mut Save, waiting: &mut Option<usize>, e: &mut Effect) {
    use settings::Page::*; let before = save.settings.clone(); let s = &mut save.settings; let flip = |b: &mut bool| *b = !*b; let slide = |v: &mut u8| match c { Change::To(n) => *v = n.min(10), Change::By(d) => *v = (*v).min(10).saturating_add_signed(d).min(10), Change::Next => {} };
    match (page, row) {
        (Graphics, 0) => { save.next_quality(); e.detail = true; return } (Graphics, 1) => { flip(&mut s.fullscreen); e.window = true } (Graphics, 2) => { flip(&mut s.vsync); e.window = true } (Graphics, 3) => { flip(&mut s.low_latency); e.window = true } (Graphics, 4) => flip(&mut s.fps), (Graphics, 5) => flip(&mut s.shake),
        (Audio, 0) => { save.muted = !save.muted; e.sound = true; save.store(); return } (Audio, 1) => { slide(&mut s.master); e.sound = true } (Audio, 2) => { slide(&mut s.effects); e.sound = true } (Audio, 3) => { slide(&mut s.ambience); e.sound = true }
        (Controls, 6) => slide(&mut s.steering), (Controls, i) if i < 6 => { if matches!(c, Change::Next) { *waiting = Some(i) } } _ => {}
    }
    if *s != before && !matches!(c, Change::To(_)) { save.store() } // a dragged slider is saved when the settings close
}

/// `--demo <folder>`: plays by itself for a few seconds and saves pictures, to check the whole program. The save is kept in that folder too.
/// `--full` after either starts in fullscreen, `--no-vsync` lets frames run as fast as they can.
/// `--demo <folder> <code>`: types the code on the map screen and lets the bot ride and boost to the win screen, then rides an official map. With `CHEESE_SERVER` it goes on to accounts and shared maps.
mod demo {
    use super::*; use bevy::{input::ButtonState, render::view::screenshot::{Screenshot, save_to_disk}}; use cheese_core::bot::Pilot;
    #[derive(Default)] pub struct Demo { at: usize, wait: f64, ms: Vec<f64>, ready: f64, asked: f64, /// pictures of the ride, and seconds of boost
        shots: usize, boosted: f64 }
    impl Demo {
        fn next(&mut self) { self.at += 1; self.wait = 0.0 }
        fn report(&mut self, a: &App_) { let mut m = std::mem::take(&mut self.ms); m.sort_by(f64::total_cmp); if !m.is_empty() { println!("frames {}, median {:.1} ms, slowest 1% {:.1} ms, slowest {:.1} ms", m.len(), m[m.len() / 2], m[m.len() * 99 / 100], m[m.len() - 1]) } let mut c = a.cost.clone(); c.sort_by(f64::total_cmp); let mut u = a.ui_cost.clone(); u.sort_by(f64::total_cmp); println!("game logic median {:.2} ms, display median {:.2} ms and slowest 1% {:.2} ms, ready after {:.1} s", c[c.len() / 2], u[u.len() / 2], u[u.len() * 99 / 100], self.ready); println!("sound {}", if a.audio.is_some() { "running" } else { "unavailable" }) }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn drive(mut s: Local<Demo>, time: Res<Time<Real>>, mut a: NonSendMut<App_>, mut keys: ResMut<ButtonInput<KeyCode>>, mut typed: MessageWriter<KeyboardInput>, window: Single<Entity, With<PrimaryWindow>>, mut commands: Commands, mut exit: MessageWriter<AppExit>) {
        let args: Vec<String> = std::env::args().collect(); let Some(at) = args.iter().position(|x| x == "--demo") else { return }; let Some(dir) = args.get(at + 1) else { return }; let code = args.get(at + 2).filter(|c| !c.starts_with("--")); let dt = time.delta_secs_f64(); if s.at > 0 { s.wait += dt; s.ms.push(dt * 1000.0) }
        let mut shot = |n: &str| { commands.spawn(Screenshot::primary_window()).observe(save_to_disk(PathBuf::from(dir).join(format!("{n}.png")))); }; use KeyCode::*; let scr = a.screens.screen(); let phase = a.game.as_ref().map(|g| g.phase); let boost = a.game.as_ref().map_or((0.0, false), |g| (g.ride.boost, g.ride.boosting)); let fill = |a: &mut App_| if let Some(g) = &mut a.game { g.ride.boost = 1.0 };
        if std::env::var_os("CHEESE_UPDATES").is_some() { match s.at { 0 if scr == Screen::Title && a.screens.news.is_some() => { println!("offered: {}", a.screens.news.clone().unwrap_or_default()); s.next() } 1 if s.wait > 1.0 => { shot("update"); s.next() } 2 if s.wait > 0.5 => { a.demo_click = Some(Click::Update); s.next() } 3 if a.screens.news.as_deref() == Some("Try update again") => { println!("refused"); exit.write(AppExit::error()); } _ => {} } }
        else if let Some(code) = code { match s.at {
            0 if scr == Screen::Title => { s.ready = time.elapsed_secs_f64(); s.next() }
            1 if s.wait > 1.0 => { keys.press(Tab); s.ms.clear(); s.next() } 2 if s.wait > 0.8 => { keys.release(Tab); println!("opening the maps: slowest frame {:.1} ms", s.ms.iter().copied().fold(0.0, f64::max)); keys.press(ArrowDown); s.next() }
            3 if s.wait > 0.2 => { keys.release(ArrowDown); keys.press(ArrowRight); s.next() } 4 if s.wait > 0.3 => { keys.release(ArrowRight); shot("map-0-stock"); s.next() } 5 if s.wait > 0.5 => { a.demo_click = Some(Click::Random); s.next() }
            6 if s.wait > 0.3 => { a.screens.chooser.seed.clear(); for c in code.chars() { for state in [ButtonState::Pressed, ButtonState::Released] { typed.write(KeyboardInput { key_code: KeyA, logical_key: Key::Character(c.to_string().into()), state, text: None, repeat: false, window: *window }); } } s.next() }
            7 if s.wait > 0.8 => { shot("map-1-pick"); s.next() } 8 if s.wait > 0.5 => { keys.press(Enter); s.asked = time.elapsed_secs_f64(); s.ms.clear(); s.next() }
            9 if scr == Screen::Ride => { println!("{} ready in {:.0} ms", a.screens.map, (time.elapsed_secs_f64() - s.asked) * 1e3); keys.release(Enter); if let Some(g) = &mut a.game { let mut p = Pilot::new(&g.ride); p.boost = true; g.pilot = Some(p); g.started = true } s.next() }
            10 if scr == Screen::Win => { println!("boosted for {:.1} s", s.boosted); s.next() } 10 if phase == Some(Phase::Ride) => { if boost.1 { if s.boosted < 0.5 && s.boosted + dt >= 0.5 { shot("map-2-boost") } s.boosted += dt } if s.wait > 4.0 * (s.shots + 1) as f64 { s.shots += 1; shot(&format!("map-2-ride{:02}", s.shots)) } } 10 | 11 if phase == Some(Phase::Fall) => { println!("the bot fell"); exit.write(AppExit::error()); }
            11 if scr == Screen::Win && s.wait > 1.0 => { s.report(&a); let r = &a.screens.result; println!("won in {:.1} s with {} falls; saved best {:?}", r.time, r.falls, a.save.best(a.map.as_ref())); s.next() }
            13 if s.wait > 0.5 && a.save.wheel() == 0 => { if let Some(g) = &mut a.game { g.leave() } a.screens.go(Screen::Title); a.demo_click = Some(Click::Skins); s.at = 100; s.wait = 0.0 } 100 if s.wait > 1.5 => { a.demo_click = Some(Click::Wheel(6)); s.next() } 101 if s.wait > 1.5 => { shot("map-h-skins"); s.next() } 102 if s.wait > 0.5 => { a.demo_click = Some(Click::Back); s.next() } 103 if s.wait > 1.2 => { shot("map-i-title"); s.at = 13; s.wait = 0.0 }
            12 if s.wait > 1.5 => { shot("map-3-win"); s.next() } 13 if s.wait > 0.5 => { if let Some(g) = &mut a.game { g.pilot = None } a.demo_click = Some(Click::Maps); s.next() }
            14 if s.wait > 0.5 => { a.demo_click = Some(Click::Stock(1)); s.next() } 15 if scr == Screen::Ride && s.wait > 1.5 => { shot("map-4-second"); println!("back on {}, best {:?}", a.screens.map, a.save.best(a.map.as_ref())); s.next() } 16 if s.wait > 0.8 => { a.demo_click = Some(Click::Settings); s.next() } 17 if s.wait > 0.6 => { shot("map-5-settings"); s.next() } 18 if s.wait > 0.3 => { a.demo_click = Some(Click::Page(settings::Page::Controls)); s.next() } 19 if s.wait > 0.6 => { shot("map-6-controls"); s.next() } 20 if s.wait > 0.3 => { a.demo_click = Some(Click::Quality); s.next() }
            21 if scr == Screen::Loading => s.next(), 22 if scr == Screen::Settings => s.next(), 23 if s.wait > 2.0 => { shot("map-7-detail"); println!("detail is now {}", a.save.quality); s.next() } 24 if s.wait > 0.3 => { a.demo_click = Some(Click::Set(4, None)); s.next() } 25 if s.wait > 0.3 => { keys.press(KeyJ); s.next() }
            26 if s.wait > 0.3 => { keys.release(KeyJ); println!("hop is now on {}", a.save.settings.key_label(4)); shot("map-8-key"); s.next() } 27 if s.wait > 0.3 => { a.demo_click = Some(Click::Back); s.next() } 28 if std::env::var_os("CHEESE_SERVER").is_none() => { exit.write(AppExit::Success); } 28 if s.wait > 0.8 => { a.demo_click = Some(Click::Online(online::Board::Account)); s.next() } 29 if s.wait > 0.3 => { a.demo_click = Some(Click::Sheet(1)); s.next() }
            30 if s.wait > 0.3 => { let name = format!("Demo{}", std::process::id()); for c in name.chars() { a.online.type_key(c) } a.online.step(1); for c in "long enough".chars() { a.online.type_key(c) } s.next() } 31 if s.wait > 0.5 => { shot("map-9-signup"); s.next() } 32 if s.wait > 0.3 => { a.demo_click = Some(Click::Sheet(11)); s.next() } 33 if s.wait > 2.0 => { shot("map-a-account"); s.next() }
            34 if s.wait > 0.3 => { a.demo_click = Some(Click::Online(online::Board::Maps)); s.next() } 35 if s.wait > 1.0 => { a.demo_click = Some(Click::Sheet(2)); s.next() } 36 if s.wait > 0.3 => { a.online.open(online::Board::Maps, code.parse().ok().as_ref()); a.demo_click = Some(Click::Sheet(2)); s.next() } 37 if s.wait > 1.5 => { a.demo_click = Some(Click::Sheet(2)); s.next() } 38 if s.wait > 0.3 => { a.online.step(1); for c in "Demo's map".chars() { a.online.type_key(c) } a.demo_click = Some(Click::Sheet(11)); s.next() }
            39 if s.wait > 2.0 => { shot("map-b-shared"); println!("after sharing: {}", a.online.hint()); s.next() } 40 if s.wait > 0.3 => { a.demo_click = Some(Click::Sheet(0)); s.next() } 41 if s.wait > 1.5 => { shot("map-c-online"); let r = a.online.rows(); println!("online maps: {:?}", r.iter().map(|r| format!("{}: {}", r.label, r.value)).collect::<Vec<_>>()); s.next() } 42 if s.wait > 0.3 => { a.demo_click = Some(Click::Times(5)); s.next() }
            43 if s.wait > 1.5 => { shot("map-d-times"); println!("leaderboard of {}: {:?}, {}", a.online.tab_label(1), a.online.rows().iter().map(|r| format!("{} {}", r.label, r.value)).collect::<Vec<_>>(), a.online.hint()); s.next() } 44 if s.wait > 0.3 => { a.demo_click = Some(Click::Sheet(2)); s.next() } 45 if s.wait > 0.8 => { a.demo_click = Some(Click::Back); s.next() } 46 if s.wait > 1.0 => { shot("map-f-ranks"); println!("selected after going back: {}", stock()[a.screens.chosen].name); s.next() } 47 if s.wait > 0.3 => { a.demo_click = Some(Click::Online(online::Board::Account)); s.next() } 48 if s.wait > 0.6 => { shot("map-e-profile"); println!("profile: {:?}", a.online.rows().iter().map(|r| format!("{} {}", r.label, r.value)).collect::<Vec<_>>()); s.next() }
            49 if s.wait > 0.3 => { a.demo_click = Some(Click::Online(online::Board::Maps)); s.next() } 50 if s.wait > 1.5 => { a.demo_click = Some(Click::Sheet(3)); s.next() } 51 if s.wait > 5.0 && scr != Screen::Ride => { println!("no shared map to ride: {}", a.online.hint()); exit.write(AppExit::Success); } 51 if scr == Screen::Ride => { println!("riding {} from the online list", a.screens.map); exit.write(AppExit::Success); } _ => {}
        } } else { match s.at {
            0 if scr == Screen::Loading && time.elapsed_secs_f64() > 0.3 => { shot("1-loading"); s.at = 1 } 1 if scr == Screen::Title => { s.at = 2; s.wait = 0.0; s.ready = time.elapsed_secs_f64() } 2 if s.wait > 2.0 => { shot("2-title"); s.at = 3 } 3 if s.wait > 2.5 => { keys.press(Enter); s.at = 4 } 4 => { keys.release(Enter); keys.press(KeyW); keys.press(ShiftLeft); fill(&mut a); s.at = 5; s.ms.clear() }
            5 if s.wait > 3.1 => { println!("with Shift: boost {boost:?}"); shot("3-boost"); s.at = 51 } 51 if s.wait > 3.3 => { keys.release(ShiftLeft); s.at = 50 } 50 if s.wait > 4.2 => { shot("3-ride"); keys.press(Space); s.at = 6 } 6 if s.wait > 4.4 => { keys.release(Space); keys.press(KeyD); s.at = 7 } 7 if scr == Screen::Ride && phase == Some(Phase::Fall) => { s.wait = 0.0; s.at = 8 } 8 if s.wait > 0.5 => { shot("4-crash"); keys.release(KeyD); keys.release(KeyW); s.at = 9 }
            9 if s.wait > 3.0 => { s.report(&a); keys.press(KeyP); s.at = 10 } 10 if s.wait > 3.5 => { keys.release(KeyP); shot("5-paused"); s.at = 11 } 11 if s.wait > 4.5 => { a.demo_click = Some(Click::Restart); keys.press(ShiftLeft); s.at = 12 }
            12 if s.wait > 4.7 => { println!("started over with only Shift: boost {boost:?}, checkpoint and time {:?}", a.game.as_ref().map(|g| (g.cp, g.time))); fill(&mut a); keys.press(KeyW); s.at = 17 } 17 if s.wait > 5.1 => { println!("paused with Shift: boost {boost:?}"); keys.press(KeyP); s.at = 13 } 13 if s.wait > 5.3 => { keys.release(KeyP); shot("6-boost-paused"); keys.release(ShiftLeft); s.at = 14 } 14 if s.wait > 5.6 => { a.demo_click = Some(Click::Resume); s.at = 15 } 15 if s.wait > 5.9 => { println!("went on without Shift: boost {boost:?}"); shot("7-resumed"); s.at = 16 } 16 if s.wait > 6.4 => { fill(&mut a); keys.press(ShiftLeft); keys.press(KeyD); s.at = 18 }
            18 if boost.1 && phase == Some(Phase::Ride) => s.at = 19, 19 if phase == Some(Phase::Fall) => { println!("fell in a boost: boost {boost:?}"); s.wait = 0.0; s.at = 20 } 20 if s.wait > 0.4 => { shot("8-boost-crash"); s.at = 21 } 21 if s.wait > 0.8 => { exit.write(AppExit::Success); } _ => {}
        } }
        if time.elapsed_secs_f64() > 110.0 { println!("demo stuck at step {} on {scr:?}", s.at); exit.write(AppExit::error()); }
    }
}
