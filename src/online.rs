//! Everything that comes from the server or the bucket: game files, maps, accounts. What was downloaded once is kept.
use cheese_core::{generate::{MapCode, VERSION, generate}, level::{CLASSIC, Level}, stock::{self, LEGACY_VERSION, STOCK, Stock, from_above}}; use cheese_ui::{Icon, Look}; use serde::{Deserialize, Serialize, de::DeserializeOwned}; use sha2::{Digest, Sha256}; use std::{path::{Path, PathBuf}, sync::{Arc, LazyLock, OnceLock, atomic::{AtomicUsize, Ordering}, mpsc}, time::Duration};

/// Built into the game; the variable of the same name overrides it for testing.
fn server() -> Result<String, String> {
    let s = std::env::var("CHEESE_SERVER").ok().or(option_env!("CHEESE_SERVER").map(Into::into)).filter(|s: &String| !s.is_empty()).ok_or("This copy of the game has no server address")?;
    if s.starts_with("https://") || s.starts_with("http://127.0.0.1:") { Ok(s.trim_end_matches('/').into()) } else { Err("The server address is not secure".into()) }
}
const NO_SERVER: &str = "Can't reach the server";
static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(8))).timeout_global(Some(Duration::from_secs(60))).http_status_as_error(false).tls_config(tls()).build().into());
pub fn tls() -> ureq::tls::TlsConfig { ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build() }
/// Status and body.
fn fetch(method: &str, url: &str, token: &str, body: Option<serde_json::Value>) -> Result<(u16, Vec<u8>), String> {
    let auth = |r: ureq::http::request::Builder| if token.is_empty() { r } else { r.header("Authorization", format!("Bearer {token}")) }; let r = auth(ureq::http::Request::builder().method(method).uri(url));
    let sent = match body { Some(b) => AGENT.run(r.header("Content-Type", "application/json").body(b.to_string()).map_err(|e| e.to_string())?), None => AGENT.run(r.body(()).map_err(|e| e.to_string())?) };
    let mut a = sent.map_err(|_| NO_SERVER.to_string())?; let status = a.status().as_u16(); Ok((status, a.body_mut().with_config().limit(64 << 20).read_to_vec().map_err(|_| NO_SERVER.to_string())?))
}
/// Asks the server; a refusal comes back as its own sentence for the player.
fn ask(method: &str, path: &str, token: &str, body: Option<serde_json::Value>) -> Result<Vec<u8>, (u16, String)> {
    #[derive(Deserialize)] struct No { error: String } let (status, bytes) = fetch(method, &format!("{}{path}", server().map_err(|e| (0, e))?), token, body).map_err(|e| (0, e))?;
    if status < 300 { Ok(bytes) } else { Err((status, serde_json::from_slice::<No>(&bytes).map_or(NO_SERVER.into(), |n| n.error))) }
}
fn json<T: DeserializeOwned>(b: Vec<u8>) -> Result<T, (u16, String)> { serde_json::from_slice(&b).map_err(|_| (0, "The server's answer makes no sense".into())) }

pub fn cache() -> Result<PathBuf, String> { ["LOCALAPPDATA", "XDG_CACHE_HOME", "HOME"].iter().find_map(|k| std::env::var_os(k)).map(|d| PathBuf::from(d).join("Cheese Wheelie")).ok_or("There is nowhere to keep the game's files".into()) }
/// Written aside first: a crash cannot leave half a file.
fn keep(p: &Path, bytes: &[u8]) -> Result<(), String> { let tmp = p.with_extension("part"); std::fs::create_dir_all(p.parent().expect("a file has a folder")).and_then(|_| std::fs::write(&tmp, bytes)).and_then(|_| std::fs::rename(&tmp, p)).map_err(|e| format!("Can't save the game's files: {e}")) }

#[derive(Deserialize)] struct File { path: String, sha256: String, size: u64 }
static ASSETS: OnceLock<PathBuf> = OnceLock::new();
/// The folder with pictures and models. Only after `prepare`.
pub fn assets() -> PathBuf { ASSETS.get().expect("the files are ready").clone() }
/// The folder is named after the whole list, so a new version of the game never mixes with an old one.
fn get_assets(step: &(dyn Fn(f64) + Sync)) -> Result<PathBuf, String> {
    if cfg!(debug_assertions) && std::env::var_os("CHEESE_DOWNLOAD").is_none() { return Ok(concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into()) }
    let list = include_str!("../assets.json"); let files: Vec<File> = serde_json::from_str(list).expect("a good list"); let has = |dir: &Path, f: &File| std::fs::metadata(dir.join(&f.path)).is_ok_and(|m| m.len() == f.size);
    if let Some(d) = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("assets"))) && files.iter().all(|f| has(&d, f)) { return Ok(d) } // installed with the game
    let dir = cache()?.join(format!("files-{}", &hex(list.as_bytes())[..12]));
    let missing: Vec<&File> = files.iter().filter(|f| !has(&dir, f)).collect(); if missing.is_empty() { return Ok(dir) }
    #[derive(Deserialize)] struct Config { assets: String } let bucket = json::<Config>(ask("GET", "/v1/config", "", None).map_err(|e| e.1)?).map_err(|e| e.1)?.assets; let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|s| { let all: Vec<_> = (0..6).map(|_| s.spawn(|| { while let Some(f) = missing.get(next.fetch_add(1, Ordering::Relaxed)) {
        let (status, bytes) = fetch("GET", &format!("{bucket}/assets/{}", f.sha256), "", None)?; if status != 200 || hex(&bytes) != f.sha256 { return Err("A game file arrived damaged".to_string()) }
        keep(&dir.join(&f.path), &bytes)?; step((done.fetch_add(1, Ordering::Relaxed) + 1) as f64 / missing.len() as f64) } Ok(()) })).collect(); all.into_iter().try_for_each(|t| t.join().expect("no panic")) })?;
    Ok(dir)
}
pub fn hex(b: &[u8]) -> String { Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }

static OFFICIAL: OnceLock<(Vec<Stock>, Vec<Arc<Level>>)> = OnceLock::new();
pub fn ready() -> bool { OFFICIAL.get().is_some() }
/// How many official maps are not legacy; they come first.
pub const NEW: usize = 20;
/// The official maps, then the legacy ones: 20, or only Classic when the others could not be fetched yet. Only after `prepare`.
pub fn stock() -> &'static [Stock] { &OFFICIAL.get().expect("the maps are ready").0 }
fn read_official(b: &[u8]) -> Option<(Vec<Stock>, Vec<Arc<Level>>)> {
    #[derive(Deserialize)] struct One { name: String, code: String, layout: Level } let all: Vec<One> = serde_json::from_slice(b).ok()?; if all.len() != NEW || !all.iter().all(|m| m.layout.usable()) { return None }
    Some(all.into_iter().map(|m| { let code = m.code.parse::<MapCode>().ok(); (Stock { name: m.name, difficulty: code.as_ref().map(|c| c.difficulty).unwrap_or_default(), mood: m.layout.look.mood, plan: m.layout.plan, path: from_above(&m.layout), code }, Arc::new(m.layout)) }).unzip())
}
/// The official maps of one version: kept from before, or else from the server.
fn official_of(version: u32, tell: &dyn Fn()) -> Option<(Vec<Stock>, Vec<Arc<Level>>)> {
    let p = cache().ok()?.join(format!("maps/official-{version}.json")); if let Some(m) = std::fs::read(&p).ok().and_then(|b| read_official(&b)) { return Some(m) }
    tell(); let b = ask("GET", &format!("/v1/official?version={version}"), "", None).ok()?; let m = read_official(&b)?; let _ = keep(&p, &b); Some(m)
}
/// The one legacy map that comes with the game.
fn only_classic() -> (Vec<Stock>, Vec<Arc<Level>>) { (vec![Stock { name: "Classic".into(), difficulty: Default::default(), code: None, mood: CLASSIC.look.mood, plan: CLASSIC.plan, path: from_above(&CLASSIC) }], vec![CLASSIC.clone()]) }
/// Made on this computer, exactly as the server would: for a first start without the internet.
fn own_official() -> (Vec<Stock>, Vec<Arc<Level>>) { STOCK.iter().map(|m| (Stock { name: m.name.clone(), difficulty: m.difficulty, code: m.code.clone(), mood: m.mood, plan: m.plan, path: m.path.clone() }, cheese_core::stock::level(m.code.as_ref()))).unzip() }
/// Gets whatever this computer does not have yet, trying until it works. Tells how far it is and what it is doing.
pub fn prepare(tell: &(dyn Fn(f64, &str) + Sync)) {
    let get = || -> Result<(), String> {
        if OFFICIAL.get().is_none() { let tell = || tell(0.02, "Fetching the maps"); let (mut m, mut l) = official_of(VERSION, &tell).unwrap_or_else(own_official); let (m5, l5) = official_of(LEGACY_VERSION, &tell).unwrap_or_else(only_classic); m.extend(m5); l.extend(l5.into_iter().map(|l| match Arc::try_unwrap(l) { Ok(l) => Arc::new(Level { old_belts: true, ..l }), Err(shared) => shared })); // Classic, which is shared, has no belts
            let _ = OFFICIAL.set((m, l)); }
        let _ = ASSETS.set(get_assets(&|k| tell(0.02 + 0.08 * k, &format!("Downloading the game's files, {:.0}%", k * 100.0)))?); Ok(())
    };
    while let Err(e) = get() { eprintln!("{e}"); tell(0.02, &format!("{e}. Trying again...")); std::thread::sleep(Duration::from_secs(4)) }
}
/// The layout of a map; None is the original course. Layouts never change, so one that was downloaded stays good.
pub fn level(code: Option<&MapCode>) -> Result<Arc<Level>, &'static str> {
    if let Some(i) = stock().iter().position(|m| m.code.as_ref() == code) { return Ok(OFFICIAL.get().expect("the maps are ready").1[i].clone()) } let code = code.expect("Classic is official"); if stock::legacy(Some(code)) { return Err("Legacy maps need the internet once. Start the game again when you are online.") }
    let p = cache().map_err(|_| NO_SERVER)?.join(format!("maps/{VERSION}-{code}.json")); if let Some(l) = std::fs::read(&p).ok().and_then(|b| Level::read(&b)) { return Ok(Arc::new(l)) }
    let b = match ask("GET", &format!("/v1/layout?code={code}&version={VERSION}"), "", None) { Ok(b) => b, Err(_) => return Ok(Arc::new(generate(code))) }; let l = Level::read(&b).ok_or("That map is damaged")?; let _ = keep(&p, &b); Ok(Arc::new(l))
}

#[derive(Serialize, Deserialize, Clone)] struct Account { token: String, username: String, /** shown until the player leaves the screen, never kept */ #[serde(skip_serializing, default)] recovery_code: Option<String> }
/// The player's best time on an official map, and where it stands.
#[derive(Deserialize, Clone, Debug, PartialEq)] pub struct Mine { pub code: String, pub ms: u32, pub rank: u32, pub of: u32 }
#[derive(Deserialize, Clone)] struct Entry { name: String, ms: u32 }
#[derive(Deserialize, Clone, Default)] struct Leaders { top: Vec<Entry>, players: u32, you: Option<Mine> }
/// How the server calls a map; None is the original course.
pub fn code_of(map: Option<&MapCode>) -> String { map.map_or("CLASSIC".into(), MapCode::to_string) }
pub fn official(map: Option<&MapCode>) -> bool { stock().iter().any(|m| m.code.as_ref() == map) }
pub fn millis(secs: f64) -> u32 { (secs * 1000.0).round().clamp(0.0, 4e9) as u32 }
#[derive(Deserialize, Clone)] struct Shared { id: i64, name: String, code: String, author: String }
enum Done { In(Account), Out, Leaders(Leaders), Maps(Vec<Shared>), Said(&'static str) }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)] pub enum Board { #[default] Account, Maps, /// the leaderboard of one official map
    Times }
pub enum Act { Ride(MapCode), /// an official map
    Stock(usize), Account }
pub struct Row { pub label: String, pub value: String, /** can be clicked */ pub live: bool }
/// The account and shared maps screens. The rows and buttons sit where the settings have theirs.
#[derive(Default)] pub struct Online { account: Option<Account>, pub board: Board, tab: usize, /** username, password, recovery code, map name, map code */ text: [String; 5], focus: usize, note: String, maps: Vec<Shared>, sure: Option<i64>, /// the official map whose leaderboard is open
    map: usize, leaders: Leaders, mine: Vec<Mine>, /// just logged in, so the times on this computer have to be compared
    fresh: bool, /// times on their way, and those that wait for their turn
    sending: Option<mpsc::Receiver<Result<Vec<Mine>, u16>>>, queue: Vec<(String, u32)>, busy: Option<mpsc::Receiver<Result<Done, (u16, String)>>> }
const PAGE: usize = 7;
fn account_file() -> Option<PathBuf> { Some(crate::save::path()?.with_file_name("account.json")) }
impl Online {
    pub fn load() -> Self { let account: Option<Account> = account_file().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()); Online { fresh: account.is_some(), account, ..Default::default() } }
    pub fn name(&self) -> Option<&str> { self.account.as_ref().map(|a| a.username.as_str()) }
    /// The place on the leaderboard of an official map.
    pub fn place(&self, map: Option<&MapCode>) -> Option<&Mine> { let c = code_of(map); self.mine.iter().find(|m| m.code == c) }
    /// Once after every login, and at the start when already logged in: who it is.
    pub fn logged_in(&mut self) -> Option<String> { if std::mem::take(&mut self.fresh) { self.name().map(Into::into) } else { None } }
    /// Sends times on official maps, in the background. An empty list only asks for the player's own.
    pub fn send(&mut self, times: Vec<(String, u32)>) {
        if self.account.is_none() { return } self.queue.extend(times); if self.sending.is_some() { return } let mut best = std::collections::BTreeMap::new(); for (c, ms) in self.queue.drain(..) { let b = best.entry(c).or_insert(ms); *b = ms.min(*b) }
        let (tx, rx) = mpsc::channel(); self.sending = Some(rx); let token = self.token(); let times: Vec<_> = best.into_iter().map(|(code, ms)| (stock::version(code.parse().ok().as_ref()), serde_json::json!({ "code": code, "ms": ms }))).collect();
        std::thread::spawn(move || { let all = [VERSION, LEGACY_VERSION].into_iter().map(|v| { let times: Vec<_> = times.iter().filter(|t| t.0 == v).map(|t| &t.1).collect(); ask("POST", "/v1/times", &token, Some(serde_json::json!({ "version": v, "times": times }))).and_then(json::<Vec<Mine>>).map_err(|e| e.0) }).collect::<Result<Vec<_>, _>>(); let _ = tx.send(all.map(|a| a.concat())); });
    }
    /// The player's best times, whenever the server has sent them.
    pub fn received(&mut self) -> Option<Vec<Mine>> {
        let r = match self.sending.as_ref()?.try_recv() { Ok(r) => r, Err(mpsc::TryRecvError::Empty) => return None, Err(_) => Err(0) }; self.sending = None; if !self.queue.is_empty() { self.send(vec![]) }
        match r { Ok(m) => { self.mine = m.clone(); Some(m) } Err(401) => { self.keep_account(None); None } Err(_) => None }
    }
    /// Opens the leaderboard of an official map.
    pub fn shown(&self) -> usize { self.map }
    pub fn open_times(&mut self, map: usize) { self.board = Board::Times; self.map = map; self.show(1) }
    /// The next or previous map.
    pub fn turn(&mut self, by: isize) { if self.board == Board::Times { self.open_times((self.map as isize + by).rem_euclid(stock().len() as isize) as usize) } }
    pub fn open(&mut self, b: Board, ridden: Option<&MapCode>) { self.board = b; if let Some(c) = ridden { self.text[4] = c.to_string() } self.show(0) }
    fn show(&mut self, tab: usize) { self.tab = tab; self.focus = 0; self.note.clear(); self.sure = None; self.text[1].clear(); self.text[2].clear(); if let Some(a) = &mut self.account { a.recovery_code = None } if self.board == Board::Maps { self.maps.clear(); self.list(None) } if self.board == Board::Times { self.focus = 99; self.leaders = Leaders::default(); let (path, token) = ({ let c = stock()[self.map].code.as_ref(); format!("/v1/times?code={}&version={}&limit={PAGE}", code_of(c), stock::version(c)) }, self.token()); self.start(move || Ok(Done::Leaders(json(ask("GET", &path, &token, None)?)?))) } }
    pub fn leave(&mut self) { self.board = Board::Account; self.show(0) }
    pub fn title(&self) -> &'static str { match self.board { Board::Account if self.account.is_some() => "Profile", Board::Account => "Account", Board::Maps => "Online maps", Board::Times => "Leaderboard" } }
    pub fn tabs(&self) -> &'static [&'static str] { match self.board { Board::Account if self.account.is_some() => &[], Board::Account => &["Log in", "Sign up", "Forgot"], Board::Maps => &["New", "Mine", "Share"], Board::Times => &["Previous", "", "Next"] } }
    /// The words on a tab.
    pub fn tab_label(&self, i: usize) -> &str { if (self.board, i) == (Board::Times, 1) { &stock()[self.map].name } else { self.tabs().get(i).unwrap_or(&"") } }
    pub fn tab(&self) -> usize { self.tab }
    pub fn focus(&self) -> usize { self.focus }
    fn needs_account(&self) -> bool { self.board == Board::Maps && self.tab > 0 && self.account.is_none() }
    /// Which texts can be typed on this page.
    fn fields(&self) -> &'static [usize] { match (self.board, self.tab) { (Board::Account, _) if self.account.is_some() => &[], (Board::Account, 2) => &[0, 2, 1], (Board::Account, _) => &[0, 1], (Board::Maps, 2) if self.account.is_some() => &[4, 3], _ => &[] } }
    pub fn rows(&self) -> Vec<Row> {
        if let (Board::Account, Some(a)) = (self.board, &self.account) { let mut v = vec![Row { label: "Logged in as".into(), value: a.username.clone(), live: false }]; if let Some(c) = &a.recovery_code { v.push(Row { label: "Recovery code".into(), value: c.clone(), live: false }) } let first = self.mine.iter().filter(|m| m.rank == 1).count(); let best = self.mine.iter().min_by_key(|m| (m.rank, std::cmp::Reverse(m.of)));
            v.push(Row { label: "Official maps finished".into(), value: format!("{} of {}", self.mine.len(), stock().len()), live: false }); if let Some(m) = best { v.push(Row { label: "First places".into(), value: first.to_string(), live: false }); v.push(Row { label: "Best place".into(), value: format!("#{} on {}", m.rank, stock().iter().find(|s| code_of(s.code.as_ref()) == m.code).map_or("", |s| &s.name)), live: false }) } return v }
        if self.board == Board::Times {
            let row = |place: u32, name: &str, ms: u32| Row { label: format!("{place}.  {name}"), value: cheese_ui::exact(ms), live: false }; let l = &self.leaders; let mut v: Vec<Row> = l.top.iter().enumerate().map(|(i, e)| row(i as u32 + 1, &e.name, e.ms)).collect();
            if let (Some(y), Some(n)) = (&l.you, self.name()) && y.rank as usize > v.len() { v.truncate(PAGE - 1); v.push(row(y.rank, n, y.ms)) } return v
        }
        let f = self.fields(); if !f.is_empty() { return f.iter().enumerate().map(|(i, &k)| Row { label: match k { 1 if self.tab == 2 => "New password", k => ["Username", "Password", "Recovery code", "Name", "Map code"][k] }.into(), value: { let t = if k == 1 { "*".repeat(self.text[1].chars().count().min(24)) } else { self.text[k].clone() }; if i == self.focus { t + "_" } else { t } }, live: true }).collect() }
        self.maps.iter().map(|m| Row { label: m.name.clone(), value: if self.tab == 1 { m.code.clone() } else { format!("{} by {}", m.code.split('-').next().unwrap_or(""), m.author) }, live: true }).collect()
    }
    pub fn hint(&self) -> String {
        if self.busy.is_some() { return "One moment...".into() } if !self.note.is_empty() { return self.note.clone() } if self.needs_account() { return "Log in to share maps and see your own.".into() }
        match (self.board, self.tab) { (Board::Account, _) if self.account.as_ref().is_some_and(|a| a.recovery_code.is_some()) => "Write this code down now. It is the only way back in if you forget your password.", (Board::Account, _) if self.account.is_some() => "Your maps are under Maps, then Online.", (Board::Account, 1) => "3 to 16 letters, digits or _ for the name, and at least 8 characters for the password.", (Board::Account, 2) => "Use the recovery code you got when you signed up.", (Board::Account, _) => "Type, and use Tab for the next line.", (Board::Times, _) => return match (&self.leaders.you, self.leaders.players) { (_, 0) => "Nobody has a time here yet. Be the first!".into(), (Some(y), n) => format!("You are number {} of {n}.", y.rank), (None, _) if self.account.is_none() => "Log in, and your times count too.".into(), (None, n) => format!("{n} so far. Finish this map to join them.") }, (_, 0) => "Click a map to ride it.", (_, 1) => "Click a map to ride it. To remove it, point at it with the arrow keys and press Delete.", _ => "Everyone can ride it, and it stays exactly as it is now." }.into()
    }
    pub fn action(&self) -> Option<(Look, Icon, &'static str)> { Some(match (self.board, self.tab) { (Board::Times, _) => (Look::Cheese, Icon::Play, "Ride it"), _ if self.needs_account() => (Look::Cheese, Icon::Play, "Log in"), (Board::Account, _) if self.account.is_some() => (Look::Blue, Icon::Back, "Log out"), (Board::Account, 0) => (Look::Cheese, Icon::Play, "Log in"), (Board::Account, 1) => (Look::Cheese, Icon::Play, "Sign up"), (Board::Account, _) => (Look::Cheese, Icon::Play, "Change it"), (_, 2) => (Look::Cheese, Icon::Flag, "Share"), _ if self.maps.len() == PAGE => (Look::Blue, Icon::Map, "Older"), _ => (Look::Blue, Icon::Again, "Newest") }) }
    /// Button `i`, counted as in the settings: tabs from 0, rows from 3, 11 the action.
    pub fn click(&mut self, i: usize) -> Option<Act> {
        if self.busy.is_some() && self.board != Board::Times { return None } match i { 0 | 2 if self.board == Board::Times => self.turn(i as isize - 1), 1 if self.board == Board::Times => {} 0..3 => self.show(i), 11 => return self.act(), _ => { self.focus = i - 3; if self.fields().is_empty() { return self.ride() } } } None
    }
    fn ride(&self) -> Option<Act> { self.maps.get(self.focus)?.code.parse().ok().map(Act::Ride) }
    pub fn enter(&mut self) -> Option<Act> { if self.busy.is_some() && self.board != Board::Times { None } else if self.fields().is_empty() && !self.maps.is_empty() && self.board == Board::Maps { self.ride() } else { self.act() } }
    pub fn step(&mut self, by: isize) { if self.board == Board::Times { return } let n = self.rows().len(); if n > 0 { self.focus = (self.focus as isize + by).rem_euclid(n as isize) as usize; self.sure = None } }
    pub fn type_key(&mut self, c: char) { let Some(&k) = self.fields().get(self.focus) else { return }; let good = match k { 0 => c.is_ascii_alphanumeric() || c == '_', 1 => !c.is_control(), 2 | 4 => c.is_ascii_alphanumeric() || c == '-', _ => c.is_ascii_alphanumeric() || " -'!?.".contains(c) }; if good && self.text[k].len() < [16, 124, 23, 24, 19][k] { self.text[k].push(if matches!(k, 2 | 4) { c.to_ascii_uppercase() } else { c }) } }
    pub fn erase(&mut self) { if let Some(&k) = self.fields().get(self.focus) { self.text[k].pop(); } }
    /// Removes one of the player's own maps, at the second press.
    pub fn remove(&mut self) {
        let Some(m) = self.maps.get(self.focus).filter(|_| self.tab == 1 && self.busy.is_none()) else { return }; if self.sure != Some(m.id) { self.sure = Some(m.id); self.note = format!("Press Delete again to remove {}.", m.name); return }
        let (path, token) = (format!("/v1/maps/{}", m.id), self.token()); self.start(move || { ask("DELETE", &path, &token, None)?; Ok(Done::Maps(mine(&token, None)?)) })
    }
    fn token(&self) -> String { self.account.as_ref().map_or(String::new(), |a| a.token.clone()) }
    fn start(&mut self, f: impl FnOnce() -> Result<Done, (u16, String)> + Send + 'static) { let (tx, rx) = mpsc::channel(); self.busy = Some(rx); self.note.clear(); self.sure = None; std::thread::spawn(move || { let _ = tx.send(f()); }); }
    fn list(&mut self, before: Option<i64>) { if self.tab == 2 || self.needs_account() { return } let (own, token) = (self.tab == 1, self.token()); self.start(move || Ok(Done::Maps(if own { mine(&token, before)? } else { maps("community", "", before)? }))) }
    fn act(&mut self) -> Option<Act> {
        if self.board == Board::Times { return Some(Act::Stock(self.map)) } if self.needs_account() { return Some(Act::Account) } let [name, password, code, map_name, map] = self.text.clone(); let token = self.token(); let enter = |path: &'static str, body: serde_json::Value| move || Ok(Done::In(json(ask("POST", path, "", Some(body))?)?));
        match (self.board, self.tab) {
            (Board::Account, _) if self.account.is_some() => self.start(move || { let _ = ask("POST", "/v1/logout", &token, None); Ok(Done::Out) }),
            (Board::Account, 2) => self.start(enter("/v1/recover", serde_json::json!({ "username": name, "recovery_code": code, "new_password": password }))),
            (Board::Account, t) => self.start(enter(if t == 0 { "/v1/login" } else { "/v1/signup" }, serde_json::json!({ "username": name, "password": password }))),
            (_, 2) => self.start(move || { ask("POST", "/v1/maps", &token, Some(serde_json::json!({ "name": map_name, "code": map, "version": VERSION })))?; Ok(Done::Said("Shared! Everyone can find it under New.")) }),
            _ => { let last = self.maps.get(PAGE - 1).map(|m| m.id); self.list(last) }
        } None
    }
    /// Takes in what the server said, if it has answered.
    pub fn poll(&mut self) {
        let Some(r) = &self.busy else { return }; let r = match r.try_recv() { Ok(r) => r, Err(mpsc::TryRecvError::Empty) => return, Err(_) => Err((0, NO_SERVER.into())) }; self.busy = None;
        match r { Ok(Done::Leaders(l)) => { self.focus = l.you.as_ref().map_or(99, |y| (y.rank as usize).min(PAGE) - 1); self.leaders = l } Ok(Done::In(a)) => { self.keep_account(Some(a)); self.fresh = true; self.text[1].clear(); self.text[2].clear(); self.tab = 0 } Ok(Done::Out) => { self.keep_account(None); self.show(0) } Ok(Done::Maps(m)) => { self.note = if m.is_empty() { "Nothing here yet.".into() } else { String::new() }; self.focus = 0; self.maps = m } Ok(Done::Said(s)) => { self.note = s.into(); self.text[3].clear() }
            Err((status, e)) => { if status == 401 && self.account.is_some() { self.keep_account(None) } self.note = e } }
    }
    fn keep_account(&mut self, a: Option<Account>) { if let Some(p) = account_file() { let r = match &a { Some(a) => keep(&p, &serde_json::to_vec(a).expect("plain data")), None => { let _ = std::fs::remove_file(&p); Ok(()) } }; if let Err(e) = r { eprintln!("{e}") } } if a.is_none() { self.mine.clear(); self.queue.clear(); self.sending = None } self.account = a }
}
fn maps(list: &str, token: &str, before: Option<i64>) -> Result<Vec<Shared>, (u16, String)> { json(ask("GET", &format!("/v1/maps?list={list}&version={VERSION}&limit={PAGE}{}", before.map_or(String::new(), |b| format!("&before={b}"))), token, None)?) }
fn mine(token: &str, before: Option<i64>) -> Result<Vec<Shared>, (u16, String)> { maps("mine", token, before) }

#[cfg(test)] mod tests { use super::*;
    #[test] fn official_maps_without_the_server() { let (m, l) = own_official(); assert_eq!((m.len(), l.len()), (NEW, NEW)); assert!(m.iter().all(|m| !stock::legacy(m.code.as_ref())) && l.iter().all(|l| l.usable())) }
    #[test] fn every_file_of_the_game_is_on_the_list() { let files: Vec<File> = serde_json::from_str(include_str!("../assets.json")).unwrap(); assert!(files.len() > 20); for f in &files { let b = std::fs::read(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")).join(&f.path)).unwrap(); assert_eq!((hex(&b), b.len() as u64), (f.sha256.clone(), f.size), "{}: run tools/assets.py", f.path) } }
    #[test] fn a_place_far_down_still_shows() {
        let (mut m, mut l) = own_official(); let old = only_classic(); m.extend(old.0); l.extend(old.1); let _ = OFFICIAL.set((m, l)); let e = |i: u32| Entry { name: format!("P{i}"), ms: 30000 + i }; let me = Mine { code: "CLASSIC".into(), ms: 51234, rank: 42, of: 60 }; let mut o = Online { board: Board::Times, account: Some(Account { token: "t".into(), username: "Me".into(), recovery_code: None }), leaders: Leaders { top: (1..=7).map(e).collect(), players: 60, you: Some(me.clone()) }, ..Default::default() };
        let r = o.rows(); assert_eq!((r.len(), r[5].label.as_str(), r[6].label.as_str(), r[6].value.as_str()), (7, "6.  P6", "42.  Me", "0:51.234")); assert_eq!(o.hint(), "You are number 42 of 60."); o.leaders.you = Some(Mine { rank: 3, ..me.clone() }); assert_eq!(o.rows()[6].label, "7.  P7"); assert!(official(None) && !official("HARD-K7QF2M".parse().ok().as_ref())); assert_eq!(millis(31.20833), 31208);
        o.mine = vec![me]; assert_eq!(o.place(None).unwrap().rank, 42); o.leave(); assert!(o.rows().iter().any(|r| r.value == "#42 on Classic"));
    }
    #[test] fn typing_moves_between_lines_and_hides_the_password() { let mut o = Online::default(); for c in "An na<_1".chars() { o.type_key(c) } o.step(1); for c in "se cret&".chars() { o.type_key(c) } let r = o.rows(); assert_eq!((r[0].value.as_str(), r[1].value.as_str()), ("Anna_1", "********_")); assert_eq!(o.text[1], "se cret&"); o.leave(); assert!(o.text[1].is_empty()) }
}
