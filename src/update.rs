//! Newer versions from GitHub. Looked for once at the start; nothing is downloaded or installed until the player clicks.
use crate::online::{cache, hex, tls}; use serde::Deserialize; use std::{io::Read, path::{Path, PathBuf}, sync::mpsc, time::Duration};
/// Where releases are. `CHEESE_UPDATES` replaces it for tests, only by something on this computer.
fn releases() -> String { std::env::var("CHEESE_UPDATES").ok().filter(|s| s.starts_with("http://127.0.0.1:")).unwrap_or("https://github.com/AyushChauhan9389/cheese-wheelie/releases".into()) }
/// `update.json`, made by tools/bundle.py.
#[derive(Deserialize, Clone, Debug, PartialEq)] struct News { version: String, sha256: String, size: u64 }
type Version = (u32, u32, u32);
fn version(s: &str) -> Option<Version> { let v: Vec<u32> = s.split('.').map(|p| p.parse().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit()))).collect::<Option<_>>()?; let [a, b, c] = v[..] else { return None }; Some((a, b, c)) }
/// Only a real, higher version counts, so an old release can never replace a newer game.
fn newer(json: &[u8], than: &str) -> Option<News> { serde_json::from_slice::<News>(json).ok().filter(|n| version(&n.version) > version(than) && n.sha256.len() == 64 && (1..1 << 30).contains(&n.size)) }
enum Said { News(News), Part(f64), Ready(PathBuf), Failed }
#[derive(Default)] pub struct Update { news: Option<News>, part: Option<f64>, failed: bool, heard: Option<mpsc::Receiver<Said>> }
impl Update {
    pub fn look() -> Self { let (tx, rx) = mpsc::channel(); std::thread::spawn(move || { if let Some(n) = get(&format!("{}/latest/download/update.json", releases())).and_then(|mut b| { let mut v = vec![]; b.by_ref().take(4096).read_to_end(&mut v).ok()?; newer(&v, env!("CARGO_PKG_VERSION")) }) { let _ = tx.send(Said::News(n)); } }); Update { heard: Some(rx), ..Default::default() } }
    /// What the button says; None when this is the newest version.
    pub fn label(&self) -> Option<String> { let n = self.news.as_ref()?; Some(match self.part { Some(p) => format!("Updating {:.0}%", p * 100.0), None if self.failed => "Try update again".into(), None => format!("Update to {}", n.version) }) }
    pub fn click(&mut self) {
        let (Some(n), None) = (self.news.clone(), self.part) else { return }; let (tx, rx) = mpsc::channel(); self.heard = Some(rx); self.part = Some(0.0); self.failed = false;
        std::thread::spawn(move || { let _ = tx.send(match download(&n, &|p| { let _ = tx.send(Said::Part(p)); }) { Some(p) => Said::Ready(p), None => Said::Failed }); });
    }
    /// True once the installer has started and the game has to close for it.
    pub fn poll(&mut self) -> bool {
        while let Some(m) = self.heard.as_ref().and_then(|h| h.try_recv().ok()) { match m { Said::News(n) => self.news = Some(n), Said::Part(p) => self.part = Some(p), Said::Failed => { self.part = None; self.failed = true } Said::Ready(p) => { if install(&p) { return true } self.part = None; self.failed = true } } } false
    }
}
fn get(url: &str) -> Option<ureq::BodyReader<'static>> {
    // no limit on the whole download, because lines can be slow
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(8))).timeout_recv_response(Some(Duration::from_secs(20))).https_only(!url.starts_with("http://127.0.0.1:")).tls_config(tls()).build().into(); Some(agent.get(url).call().ok()?.into_body().into_reader())
}
/// The installer, only if it is exactly the one that was announced.
fn download(n: &News, step: &dyn Fn(f64)) -> Option<PathBuf> {
    let name = format!("Cheese-Wheelie-{}-Setup.exe", n.version); let mut from = get(&format!("{}/download/v{}/{name}", releases(), n.version))?.take(n.size + 1); let mut all = Vec::with_capacity(n.size as usize); let mut buf = vec![0; 1 << 16]; let mut told = 0;
    loop { let k = from.read(&mut buf).ok()?; if k == 0 { break } all.extend_from_slice(&buf[..k]); let now = all.len() as u64 * 100 / n.size; if now > told { told = now; step(now as f64 / 100.0) } }
    if all.len() as u64 != n.size || hex(&all) != n.sha256.to_ascii_lowercase() { eprintln!("the update arrived damaged"); return None }
    let dir = cache().ok()?.join("update"); let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(&dir).ok()?; let p = dir.join(name); std::fs::write(&p, all).ok()?; Some(p)
}
/// Shows its own progress, then opens the new game. A test run stays out of sight and does not reopen it.
fn install(p: &Path) -> bool { let quiet: &[&str] = if crate::testing() { &["/VERYSILENT", "/REOPEN=0"] } else { &["/SILENT", "/REOPEN=1"] }; std::process::Command::new(p).args(["/SP-", "/SUPPRESSMSGBOXES", "/NOCANCEL", "/NORESTART", "/FORCECLOSEAPPLICATIONS"]).args(quiet).spawn().map_err(|e| eprintln!("{e}")).is_ok() }
#[cfg(test)] mod tests { use super::*;
    #[test] fn only_real_newer_versions_count() {
        let say = |v: &str| format!(r#"{{"version":"{v}","sha256":"{}","size":5}}"#, "a".repeat(64)); let ok = |v: &str| newer(say(v).as_bytes(), "0.9.2").is_some();
        assert!(ok("0.10.0") && ok("0.9.10") && ok("1.0.0")); for bad in ["0.9.2", "0.9.1", "0.8.11", "1.0", "1.0.0/../x", "+1.0.0", "", "1.0.0.0"] { assert!(!ok(bad), "{bad}") } assert!(newer(b"<html>", "0.1.0").is_none()); assert!(version(env!("CARGO_PKG_VERSION")).is_some());
    }
}
