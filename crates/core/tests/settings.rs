use std::fs;

use sfe_core::settings::{AiSettings, Settings, load_settings, save_settings};
use tempfile::tempdir;

#[test]
fn missing_file_gives_defaults_with_ai_off() {
    let d = tempdir().unwrap();
    let s = load_settings(d.path());
    assert_eq!(s.theme, "system");
    assert!(!s.ai.enabled && s.ai.roots.is_empty());
}

#[test]
fn broken_settings_are_kept_and_defaults_used() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("settings.json"), "{ \"ai\": { \"enabled\": true,").unwrap();
    let s = load_settings(d.path());
    assert!(d.path().join("settings.broken.json").exists());
    assert!(!s.ai.enabled);
}

#[test]
fn settings_round_trip() {
    let d = tempdir().unwrap();
    let dir = d.path().join("chưa có");
    let saved = Settings { label_ids: Default::default(), sleepers: vec!["C:\\a.exe".into()], theme: "dark".into(), ai: AiSettings { enabled: true, roots: vec!["C:\\Ảnh".into()] }, pins: vec!["D:\\Ghim".into()], favorites: vec!["D:\\a.txt".into()], model: Default::default(), index: Default::default(), rules: Vec::new(), labels: Default::default(), commands: Vec::new() };
    save_settings(&dir, &saved).unwrap();
    save_settings(&dir, &saved).unwrap();
    assert_eq!(load_settings(&dir), saved);
}

#[test]
fn settings_saved_with_bom_are_read() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("settings.json"), "\u{feff}{\"theme\":\"dark\"}").unwrap();
    assert_eq!(load_settings(d.path()).theme, "dark");
}

#[test]
fn settings_written_before_pins_still_load() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.json"), r#"{"theme":"dark","ai":{"enabled":false,"roots":[]}}"#).unwrap();
    let settings = sfe_core::settings::load_settings(dir.path());
    assert_eq!(settings.theme, "dark");
    assert!(settings.pins.is_empty());
    assert!(settings.favorites.is_empty());
}
