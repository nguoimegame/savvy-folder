use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use sfe_core::settings::{broken_copy, read_settings, update_settings};

const GOOD: &str = r#"{"theme":"dark","ai":{"enabled":true,"roots":["C:\\x"]}}"#;

fn backups(dir: &Path) -> Vec<String> {
    let mut texts: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("settings.broken"))
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect();
    texts.sort();
    texts
}

fn set_light(dir: &Path) -> bool {
    update_settings(dir, |s| {
        s.theme = "light".into();
        Ok(())
    })
    .is_ok()
}

#[test]
fn a_locked_file_is_never_overwritten() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("settings.json");
    std::fs::write(&file, GOOD).unwrap();
    let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
    assert!(read_settings(d.path()).is_err());
    assert!(!set_light(d.path()));
    drop(lock);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), GOOD);
}

#[test]
fn a_broken_file_that_cannot_be_moved_is_kept() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("settings.json");
    std::fs::write(&file, "{ hỏng").unwrap();
    // Cho đọc nhưng không cho đổi tên, như một trình soạn thảo đang giữ file.
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&file).unwrap();
    assert!(!set_light(d.path()));
    drop(held);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ hỏng");
}

#[test]
fn every_broken_version_is_kept() {
    let d = tempfile::tempdir().unwrap();
    for text in ["{ một", "{ hai"] {
        std::fs::write(d.path().join("settings.json"), text).unwrap();
        assert!(set_light(d.path()));
    }
    assert_eq!(backups(d.path()), ["{ hai", "{ một"]);
    assert!(broken_copy(d.path()).unwrap().ends_with("settings.broken-2.json"));
}

#[test]
fn reading_changes_nothing() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("settings.json"), "{ dở dang").unwrap();
    assert!(read_settings(d.path()).is_err());
    assert!(backups(d.path()).is_empty());
    assert!(read_settings(Path::new("tương đối")).is_err());
    assert!(!read_settings(&d.path().join("chưa có")).unwrap().ai.enabled);
}
