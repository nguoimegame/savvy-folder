use std::fs;

use sfe_core::theme::{load_themes, parse_theme};
use tempfile::tempdir;

const LIGHT: &str = include_str!("../../../themes/light.json");
const BUILTIN: [&str; 12] = [
    "light",
    "dark",
    "savvy-paper",
    "savvy-sea",
    "savvy-blossom",
    "savvy-midnight",
    "savvy-charcoal",
    "savvy-violet",
    "savvy-spring",
    "savvy-summer",
    "savvy-autumn",
    "savvy-winter",
];

/// Built-in light theme with one field modified.
fn edited(change: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut v: serde_json::Value = serde_json::from_str(LIGHT).unwrap();
    v["id"] = "mine".into();
    change(&mut v);
    v.to_string()
}

#[test]
fn every_builtin_theme_is_loaded_in_order() {
    let set = load_themes(&tempdir().unwrap().path().join("không có"));
    assert_eq!(set.themes.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), BUILTIN);
    let files = fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../themes")).unwrap().count();
    assert_eq!(files, BUILTIN.len(), "mỗi file trong themes/ phải được nhúng vào app");
}

#[test]
fn rejects_css_in_value() {
    let issues = parse_theme(&edited(|v| v["tokens"]["acc"] = "red;}body{".into())).unwrap_err();
    assert_eq!(issues[0].path, "tokens.acc");
}

#[test]
fn reports_every_problem_at_once() {
    let json = edited(|v| {
        let tokens = v["tokens"].as_object_mut().unwrap();
        tokens.remove("ink");
        tokens.insert("foo".into(), "#000000".into());
    });
    let issues = parse_theme(&json).unwrap_err();
    assert_eq!(issues.len(), 2, "{issues:?}");
}

#[test]
fn rejects_low_contrast() {
    let issues = parse_theme(&edited(|v| v["tokens"]["ink"] = v["tokens"]["surface"].clone())).unwrap_err();
    assert!(issues[0].message.contains("4,5"), "{issues:?}");
}

#[test]
fn see_through_text_counts_as_low_contrast() {
    let issues = parse_theme(&edited(|v| v["tokens"]["ink"] = "#1a202320".into())).unwrap_err();
    assert!(issues[0].message.contains("4,5"), "{issues:?}");
}

#[test]
fn file_saved_with_bom_is_accepted() {
    assert!(parse_theme(&format!("\u{feff}{LIGHT}")).is_ok());
}

#[test]
fn not_json_is_one_clear_issue() {
    let issues = parse_theme("{ \"id\": ").unwrap_err();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].message, "Không phải JSON hợp lệ (dòng 1, cột 8).");
}

#[test]
fn broken_user_theme_does_not_hide_others() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("half.json"), "{ \"id\": ").unwrap();
    let set = load_themes(d.path());
    assert_eq!((set.themes.len(), set.problems.len()), (BUILTIN.len(), 1));
}

#[test]
fn user_theme_is_added_and_duplicate_id_is_reported() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("a.json"), edited(|_| {})).unwrap();
    fs::write(d.path().join("b.json"), LIGHT).unwrap();
    let set = load_themes(d.path());
    assert_eq!(set.themes.len(), BUILTIN.len() + 1);
    assert_eq!(set.themes.last().unwrap().id, "mine");
    assert_eq!(set.problems.len(), 1);
}

#[test]
fn missing_user_folder_is_fine() {
    let d = tempdir().unwrap();
    assert!(load_themes(&d.path().join("không có")).problems.is_empty());
}
