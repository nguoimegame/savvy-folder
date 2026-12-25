//! Tên kết thúc bằng dấu chấm, dấu cách: Win32 bỏ phần đó đi và trỏ sang file khác.
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use serde_json::json;
use sfe_core::access::Caller;
use sfe_core::action::Registry;
use sfe_core::listing::{ListEvent, Listing, View};
use sfe_core::path::{exact, is_ambiguous, same_folder};
use sfe_core::settings::AiSettings;

fn verbatim(dir: &Path, name: &str) -> PathBuf {
    PathBuf::from(format!(r"\\?\{}\{name}", dir.display()))
}

fn twins() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for (name, body) in [("note.txt", "thường"), ("note.txt.", "chấm"), ("note.txt ", "cách")] {
        std::fs::write(verbatim(d.path(), name), body).unwrap();
    }
    std::fs::create_dir(verbatim(d.path(), "kho.")).unwrap();
    std::fs::write(verbatim(d.path(), r"kho.\trong.txt"), "x").unwrap();
    d
}

fn open(dir: &Path) -> std::sync::Arc<Listing> {
    let (tx, rx) = mpsc::channel();
    let listing = Listing::open(dir, View::default(), move |e| {
        let _ = tx.send(e);
    });
    while !matches!(rx.recv().unwrap(), ListEvent::Done { .. } | ListEvent::Failed { .. }) {}
    listing
}

#[test]
fn only_win32_hostile_names_are_ambiguous() {
    for bad in [r"C:\a\x.", r"C:\a\x ", r"C:\a.\x", r"C:\a\nul"] {
        assert!(is_ambiguous(Path::new(bad)), "{bad}");
        assert!(exact(Path::new(bad)).to_str().unwrap().starts_with(r"\\?\"), "{bad}");
    }
    for fine in [r"C:\a\x.txt", r"C:\a\.env", r"C:\a\aux.c", r"C:\", r"\\máy\chung\a"] {
        assert!(!is_ambiguous(Path::new(fine)), "{fine}");
        assert_eq!(exact(Path::new(fine)), Path::new(fine));
    }
}

#[test]
fn each_row_reads_its_own_file() {
    let d = twins();
    let listing = open(d.path());
    for row in listing.page(0, 50).rows.iter().filter(|r| r.name.starts_with("note")) {
        let expected = match row.name.chars().last() {
            Some('.') => "chấm",
            Some(' ') => "cách",
            _ => "thường",
        };
        assert_eq!(std::fs::read_to_string(listing.path_of(row.id).unwrap()).unwrap(), expected, "{:?}", row.name);
    }
}

#[test]
fn folder_ending_in_dot_opens_itself() {
    let d = twins();
    std::fs::create_dir(d.path().join("kho")).unwrap();
    let listing = open(d.path());
    let row = listing.page(0, 50).rows.into_iter().find(|r| r.name == "kho.").unwrap();
    let names: Vec<String> = open(&listing.path_of(row.id).unwrap()).page(0, 9).rows.into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["trong.txt"]);
}

#[test]
fn ai_reads_and_finds_the_named_file() {
    let d = twins();
    let ai = Caller::Ai(AiSettings { enabled: true, roots: vec![d.path().into()] });
    let registry = Registry::standard();
    let path = format!(r"{}\note.txt.", d.path().display());
    let read = registry.run("read_text", &ai, json!({ "path": path })).unwrap();
    assert_eq!(read["text"], "chấm");
    let listed = registry.run("list_folder", &ai, json!({ "path": d.path() })).unwrap();
    for item in listed["items"].as_array().unwrap() {
        let path = item["path"].as_str().unwrap();
        assert!(!path.starts_with(r"\\?\"), "{path}");
        assert!(registry.run("file_info", &ai, json!({ "path": path })).is_ok(), "{path}");
    }
    let found = registry.run("find_by_name", &ai, json!({ "root": d.path(), "query": "trong" })).unwrap();
    assert_eq!(found["items"].as_array().unwrap().len(), 1);
}

#[test]
fn ids_are_found_again_by_name() {
    let d = twins();
    let listing = open(d.path());
    let rows = listing.page(0, 50).rows;
    let wanted: Vec<String> = vec!["note.txt ".into(), "không có".into()];
    let ids = listing.ids_of(&wanted);
    assert_eq!(ids, vec![rows.iter().find(|r| r.name == "note.txt ").unwrap().id]);
}

#[test]
fn same_folder_is_exact() {
    let same = |a: &str, b: &str| same_folder(&[PathBuf::from(a), PathBuf::from(b)]);
    assert!(same(r"C:\Ảnh\1", r"C:\Ảnh\2"));
    // Thư mục phân biệt hoa thường (WSL, git) có thể chứa cả `a` lẫn `A`.
    assert!(!same(r"C:\a\1", r"C:\A\2"));
    assert!(!same(r"C:\a\1", r"C:\b\1"));
    assert!(!same(r"C:\1", r"C:\a\1"));
    assert!(same(r"\\?\C:\a.\1", r"C:\a.\2"));
    assert!(same_folder(&[]) && same_folder(&[PathBuf::from(r"C:\1")]));
}
