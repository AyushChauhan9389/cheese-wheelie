//! Best time and settings, kept in the user's application data folder.
use cheese_render::{Tier, WHEELS}; use serde::{Deserialize, Serialize}; use cheese_core::generate::{MapCode, VERSION}; use std::{collections::BTreeMap, path::PathBuf};
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] #[serde(default)] pub struct Save { /// on Classic, which is gone; kept so that an old save loses nothing
    pub best: Option<f64>, /// on random maps, by code and generator version
    bests: BTreeMap<String, f64>, /// the account that the times on this computer belong to: the first one that logged in
    pub owner: Option<String>, pub muted: bool, /// which wheel is under the mouse, by the name of its files
    pub wheel: String, pub quality: String, pub settings: crate::settings::Settings }
impl Default for Save { fn default() -> Self { Save { best: None, bests: BTreeMap::new(), owner: None, muted: false, wheel: "classic".into(), quality: "high".into(), settings: Default::default() } } }
const LEVELS: [(&str, Tier); 3] = [("high", Tier::High), ("medium", Tier::Medium), ("low", Tier::Low)];
/// The self-playing test keeps everything in its own folder, never with the player's.
pub fn path() -> Option<PathBuf> {
    if crate::testing() { return Some(PathBuf::from(std::env::args().skip_while(|a| a != "--demo").nth(1)?).join("save.json")) }
    let dir = ["APPDATA", "XDG_CONFIG_HOME"].iter().find_map(|k| std::env::var_os(k).map(PathBuf::from)).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?; Some(dir.join("Cheese Wheelie").join("save.json"))
}
fn key(c: &MapCode) -> String { format!("{c}/{VERSION}") }
impl Save {
    pub fn load() -> Self { path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    /// Playing on matters more than saving, so problems are only reported.
    pub fn store(&self) {
        let Some(p) = path() else { return }; let tmp = p.with_extension("tmp"); // written aside first: a crash cannot leave half a file
        let done = std::fs::create_dir_all(p.parent().expect("save file has a folder")).and_then(|_| std::fs::write(&tmp, serde_json::to_vec_pretty(self).expect("save is plain data"))).and_then(|_| std::fs::rename(&tmp, &p)); if let Err(e) = done { eprintln!("could not save {}: {e}", p.display()) }
    }
    /// `None` is Classic, from old saves.
    pub fn best(&self, map: Option<&MapCode>) -> Option<f64> { match map { None => self.best, Some(c) => self.bests.get(&key(c)).copied() } }
    pub fn set_best(&mut self, map: Option<&MapCode>, time: f64) { match map { None => self.best = Some(time), Some(c) => { self.bests.insert(key(c), time); } } }
    /// Whether this account may have the times on this computer. The first one to ask gets them.
    pub fn belongs_to(&mut self, name: &str) -> bool { self.owner.get_or_insert_with(|| name.into()) == name }
    pub fn wheel(&self) -> usize { WHEELS.iter().position(|w| w.0 == self.wheel).unwrap_or(0) }
    pub fn set_wheel(&mut self, i: usize) { self.wheel = WHEELS[i].0.into() }
    pub fn tier(&self) -> Tier { LEVELS.iter().find(|l| l.0 == self.quality).map_or(Tier::High, |l| l.1) }
    pub fn next_quality(&mut self) { let i = LEVELS.iter().position(|l| l.0 == self.quality).unwrap_or(0); self.quality = LEVELS[(i + 1) % 3].0.into() }
}
#[cfg(test)] mod tests { use super::*;
    #[test] fn times_belong_to_the_first_account() { let mut s = Save::default(); assert!(s.belongs_to("Anna") && !s.belongs_to("Ben") && s.belongs_to("Anna")); let old: Save = serde_json::from_str(r#"{"best":46.8}"#).unwrap(); assert_eq!(old.owner, None) }
    #[test] fn a_save_from_0_6_0_loses_nothing() {
        let old = r#"{"best":46.8,"bests":{"HARD-STILTON/5":34.5,"EASY-CHEDDAR/6":20.0,"HARD-K7QF2M/6":51.5},"owner":"Anna","muted":true,"wheel":"donut","quality":"medium","settings":{"master":4,"fullscreen":true,"steering":7,"keys":["KeyA","KeyD","KeyW","KeyS","ShiftLeft","KeyR"]}}"#; let s: Save = serde_json::from_str(old).unwrap();
        assert_eq!((s.best(None), s.owner.as_deref(), s.muted, WHEELS[s.wheel()].0, s.tier(), s.settings.master, s.settings.key_label(4).as_str()), (Some(46.8), Some("Anna"), true, "donut", Tier::Medium, 4, "Left Shift")); assert_eq!(s.best("EASY-CHEDDAR".parse().ok().as_ref()), None);
        let kept: serde_json::Value = serde_json::to_value(&s).unwrap(); let old: serde_json::Value = serde_json::from_str(old).unwrap(); for k in ["best", "bests", "owner", "wheel"] { assert_eq!(kept[k], old[k]) }
    }
    #[test] fn wheels_are_kept_and_odd_ones_fall_back() { let mut s = Save::default(); for i in 0..WHEELS.len() { s.set_wheel(i); let s: Save = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap(); assert_eq!(s.wheel(), i) } let s: Save = serde_json::from_str(r#"{"wheel":"square"}"#).unwrap(); assert_eq!(s.wheel(), 0) }
    #[test] fn quality_cycles_and_odd_files_fall_back() { let mut s = Save::default(); for q in ["medium", "low", "high"] { s.next_quality(); assert_eq!(s.quality, q) } let s: Save = serde_json::from_str(r#"{"quality":"ultra","extra":1}"#).unwrap(); assert_eq!(s.tier(), Tier::High); assert_eq!(s.best, None) }
    #[test] fn each_map_has_its_own_best() {
        let old: Save = serde_json::from_str(r#"{"best":46.8,"muted":true,"quality":"low"}"#).unwrap(); let mut s = old; let (a, b): (MapCode, MapCode) = ("HARD-CHEESE".parse().unwrap(), "EASY-CHEESE".parse().unwrap());
        s.set_best(Some(&a), 50.0); let s: Save = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap(); assert_eq!((s.best(None), s.best(Some(&a)), s.best(Some(&b))), (Some(46.8), Some(50.0), None));
    } }
