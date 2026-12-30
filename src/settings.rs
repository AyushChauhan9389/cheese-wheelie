//! What the player can change, kept in the save file.
use bevy::prelude::KeyCode; use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub enum Page { #[default] Graphics, Audio, Controls }
impl Page { pub const ALL: [Page; 3] = [Page::Graphics, Page::Audio, Page::Controls]; }
/// Volumes and steering run from 0 to 10.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] #[serde(default)]
pub struct Settings { pub master: u8, pub effects: u8, /// rolling and wind
    pub ambience: u8, pub fullscreen: bool, pub vsync: bool, /// show each frame as soon as it is done instead of queueing it
    pub low_latency: bool, pub fps: bool, pub shake: bool, pub steering: u8, keys: [String; 6] }
const DEFAULT_KEYS: [KeyCode; 6] = [KeyCode::KeyA, KeyCode::KeyD, KeyCode::KeyW, KeyCode::KeyS, KeyCode::Space, KeyCode::KeyR];
impl Default for Settings { fn default() -> Self { Settings { master: 10, effects: 10, ambience: 10, fullscreen: false, vsync: true, low_latency: true, fps: false, shake: true, steering: 5, keys: DEFAULT_KEYS.map(name) } } }
pub const ACTIONS: [&str; 6] = ["Lean left", "Lean right", "Roll", "Brake", "Hop", "Last checkpoint"];
/// Keys an action can have. P, M, Tab, Enter, Escape and F11 already do something else.
const KEYS: [KeyCode; 56] = { use KeyCode::*; [KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyN, KeyO, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ArrowLeft, ArrowRight, ArrowUp, ArrowDown, Space, ShiftLeft, ShiftRight, Comma, Period, Slash, Semicolon, Quote, Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9] };
fn name(k: KeyCode) -> String { format!("{k:?}") }
/// What is printed on the key.
fn label(k: KeyCode) -> String { let n = name(k); let n = n.strip_prefix("Key").or(n.strip_prefix("Digit")).or(n.strip_prefix("Arrow")).unwrap_or(&n); match n { "ShiftLeft" => "Left Shift".into(), "ShiftRight" => "Right Shift".into(), "Comma" => ",".into(), "Period" => ".".into(), "Slash" => "/".into(), "Semicolon" => ";".into(), "Quote" => "'".into(), n => n.strip_prefix("Numpad").map_or(n.to_string(), |d| format!("Num {d}")) } }
/// Shift boosts, unless it has been given another job.
pub fn boost_keys(binds: [KeyCode; 6]) -> impl Iterator<Item = KeyCode> { [KeyCode::ShiftLeft, KeyCode::ShiftRight].into_iter().filter(move |k| !binds.contains(k)) }
/// Loudness for a setting from 0 to 10; squared, because ears do not hear in straight lines.
fn loudness(v: u8) -> f32 { (v.min(10) as f32 / 10.0).powi(2) }
impl Settings {
    /// The key for each action. A damaged or repeated entry falls back to the usual key.
    pub fn keys(&self) -> [KeyCode; 6] { let k = std::array::from_fn(|i| KEYS.into_iter().find(|k| name(*k) == self.keys[i]).unwrap_or(DEFAULT_KEYS[i])); if (0..6).any(|i| k[..i].contains(&k[i])) { DEFAULT_KEYS } else { k } }
    pub fn key_label(&self, action: usize) -> String { label(self.keys()[action]) }
    /// Empty when both Shift keys do something else.
    pub fn boost_label(&self) -> String { let k: Vec<_> = boost_keys(self.keys()).collect(); match k[..] { [k] => label(k), [] => String::new(), _ => "Shift".into() } }
    /// Gives an action a new key. If another action had it, the two swap. False for keys that cannot be used.
    pub fn bind(&mut self, action: usize, key: KeyCode) -> bool { if !KEYS.contains(&key) { return false } let mut k = self.keys(); if let Some(other) = k.iter().position(|x| *x == key) { k[other] = k[action] } k[action] = key; self.keys = k.map(name); true }
    pub fn reset_controls(&mut self) { let d = Settings::default(); self.keys = d.keys; self.steering = d.steering }
    pub fn volumes(&self) -> [f32; 3] { [self.master, self.effects, self.ambience].map(loudness) }
    /// 1 is the usual steering; from half to one and a half times as quick.
    pub fn steer(&self) -> f64 { 0.5 + self.steering.min(10) as f64 * 0.1 }
}
#[cfg(test)] mod tests { use super::*;
    #[test] fn keys_swap_instead_of_doubling_up() { let mut s = Settings::default(); assert!(s.bind(4, KeyCode::KeyW)); assert_eq!((s.keys()[4], s.keys()[2]), (KeyCode::KeyW, KeyCode::Space)); assert!(!s.bind(0, KeyCode::Escape) && !s.bind(0, KeyCode::KeyP)); assert_eq!(s.keys()[0], KeyCode::KeyA); s.reset_controls(); assert_eq!(s.keys(), DEFAULT_KEYS) }
    #[test] fn odd_files_still_leave_the_game_playable() { let s: Settings = serde_json::from_str(r#"{"keys":["KeyA","KeyA","Nonsense","KeyS","Space","KeyR"],"master":99}"#).unwrap(); assert_eq!(s.keys(), DEFAULT_KEYS); assert_eq!(s.volumes()[0], 1.0); assert!(s.vsync) }
    #[test] fn shift_boosts_unless_it_has_another_job() { let mut s = Settings::default(); assert_eq!(s.boost_label(), "Shift"); s.bind(4, KeyCode::ShiftLeft); assert_eq!((s.boost_label().as_str(), boost_keys(s.keys()).collect::<Vec<_>>()), ("Right Shift", vec![KeyCode::ShiftRight])); s.bind(5, KeyCode::ShiftRight); assert_eq!(s.boost_label(), "") }
    #[test] fn every_key_has_a_short_label() { for k in KEYS { let l = label(k); assert!((1..=11).contains(&l.len()), "{l}") } }
}
