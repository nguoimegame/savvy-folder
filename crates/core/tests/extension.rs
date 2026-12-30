use std::fs;
use std::path::Path;
use std::process::Command;

use sfe_core::extension::{ExtensionStore, check_extension};
use tempfile::{TempDir, tempdir};

fn manifest(id: &str, formats: &str) -> String {
    format!(
        r#"{{ "api": 1, "id": "{id}", "name": "Xem {id}", "version": "1.0.0", "entry": "index.html", "extensions": {formats}, "maxBytes": 1024 }}"#
    )
}

fn add(root: &Path, id: &str, formats: &str) {
    let dir = root.join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("manifest.json"), manifest(id, formats)).unwrap();
    fs::write(dir.join("index.html"), format!("<p>{id}</p>")).unwrap();
}

/// Built-in dir has `text` and `_sdk`; user dir is empty.
fn roots() -> (TempDir, std::path::PathBuf, std::path::PathBuf) {
    let d = tempdir().unwrap();
    let (builtin, user) = (d.path().join("builtin"), d.path().join("user"));
    add(&builtin, "text", r#"["txt", "md"]"#);
    fs::create_dir_all(builtin.join("_sdk")).unwrap();
    fs::write(builtin.join("_sdk/sfe-viewer.js"), "// sdk").unwrap();
    fs::create_dir_all(&user).unwrap();
    (d, builtin, user)
}

#[test]
fn user_viewer_wins_over_builtin() {
    let (_d, builtin, user) = roots();
    add(&user, "my-text", r#"["txt"]"#);
    let store = ExtensionStore::load(&builtin, &user);
    assert_eq!(store.viewer_for("txt").unwrap().id, "my-text");
    assert_eq!(store.viewer_for("md").unwrap().id, "text");
    assert!(store.viewer_for("exe").is_none());
    assert!(store.problems().is_empty());
}

#[test]
fn format_lookup_ignores_case() {
    let (_d, builtin, user) = roots();
    assert!(ExtensionStore::load(&builtin, &user).viewer_for("TXT").is_some());
}

#[test]
fn serves_own_files_and_shared_sdk() {
    let (_d, builtin, user) = roots();
    let store = ExtensionStore::load(&builtin, &user);
    let page = store.asset("text", "index.html").unwrap();
    assert_eq!((page.bytes.as_slice(), page.mime), (&b"<p>text</p>"[..], "text/html; charset=utf-8"));
    assert_eq!(store.asset("_sdk", "sfe-viewer.js").unwrap().mime, "text/javascript; charset=utf-8");
}

#[test]
fn asset_cannot_escape() {
    let (d, builtin, user) = roots();
    fs::write(builtin.join("secret.txt"), "bí mật").unwrap();
    let outside = d.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("secret.txt"), "bí mật").unwrap();
    let made = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(builtin.join("text").join("link"))
        .arg(&outside)
        .output()
        .unwrap();
    assert!(made.status.success(), "không tạo được junction");

    let store = ExtensionStore::load(&builtin, &user);
    let absolute = outside.join("secret.txt").display().to_string();
    for rel in ["../secret.txt", "..\\secret.txt", "..%2fsecret.txt", "C:/Windows/win.ini", &absolute, "link/secret.txt", "", "."] {
        assert!(store.asset("text", rel).is_err(), "{rel:?} lẽ ra phải bị từ chối");
    }
    assert!(store.asset("..", "secret.txt").is_err());
}

#[test]
fn check_lists_all_manifest_issues() {
    let d = tempdir().unwrap();
    let dir = d.path().join("text");
    fs::create_dir_all(&dir).unwrap();
    let json = r#"{ "api": 2, "id": "Text", "name": "X", "version": "1", "extensions": ["txt"], "maxBytes": 10 }"#;
    fs::write(dir.join("manifest.json"), json).unwrap();
    let issues = check_extension(&dir).unwrap_err();
    assert_eq!(issues.len(), 3, "{issues:?}");
}

#[test]
fn check_rejects_bad_formats_size_and_missing_entry_file() {
    let d = tempdir().unwrap();
    let dir = d.path().join("abc");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("manifest.json"), manifest("abc", r#"[".txt"]"#).replace("1024", "0")).unwrap();
    let paths: Vec<String> = check_extension(&dir).unwrap_err().into_iter().map(|i| i.path).collect();
    assert_eq!(paths, ["entry", "extensions", "maxBytes"]);
}

#[test]
fn bad_extension_does_not_block_good_ones() {
    let (_d, builtin, user) = roots();
    fs::create_dir_all(user.join("broken")).unwrap();
    fs::write(user.join("broken/manifest.json"), "{ \"api\": ").unwrap();
    let store = ExtensionStore::load(&builtin, &user);
    assert!(store.viewer_for("txt").is_some());
    assert_eq!(store.problems().len(), 1);
}

#[test]
fn user_cannot_replace_a_builtin_id() {
    let (_d, builtin, user) = roots();
    add(&user, "text", r#"["txt"]"#);
    let store = ExtensionStore::load(&builtin, &user);
    assert_eq!(store.asset("text", "index.html").unwrap().bytes, b"<p>text</p>");
    assert_eq!(store.problems().len(), 1);
}

#[test]
fn an_extension_may_only_suggest_commands() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("user").join("cong-cu");
    fs::create_dir_all(&dir).unwrap();
    let json = r#"{"api":1,"id":"cong-cu","name":"Công cụ","version":"1.0.0","commands":[{"name":"Mở bằng Notepad","program":"notepad.exe","args":"{path}"}]}"#;
    fs::write(dir.join("manifest.json"), json).unwrap();
    let store = sfe_core::extension::ExtensionStore::load(&d.path().join("builtin"), &d.path().join("user"));
    assert!(store.problems().is_empty());
    let commands = store.commands();
    assert_eq!((commands[0].name.as_str(), commands[0].args.as_str()), ("Công cụ: Mở bằng Notepad", "{path}"));

    fs::write(dir.join("manifest.json"), json.replace("notepad.exe", "")).unwrap();
    assert!(sfe_core::extension::check_extension(&dir).is_err());
}

#[test]
fn an_extension_may_only_compare() {
    let (_d, builtin, user) = roots();
    let compare = |root: &Path, id: &str, page: &str| {
        let dir = root.join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("index.html"), "x").unwrap();
        fs::write(dir.join("manifest.json"), format!(r#"{{"api":1,"id":"{id}","name":"S","version":"1","compare":{page}}}"#)).unwrap();
        dir
    };
    assert!(ExtensionStore::load(&builtin, &user).comparer().is_none());
    compare(&builtin, "savvy-compare", r#"{"entry":"index.html","maxBytes":10}"#);
    let store = ExtensionStore::load(&builtin, &user);
    assert!(store.problems().is_empty());
    assert_eq!(store.comparer().unwrap().compare.as_ref().unwrap().max_bytes, 10);

    let mine = compare(&user, "cua-toi", r#"{"entry":"index.html","maxBytes":5}"#);
    assert_eq!(ExtensionStore::load(&builtin, &user).comparer().unwrap().id, "cua-toi");

    compare(&user, "cua-toi", r#"{"entry":"../thoat.html","maxBytes":0}"#);
    let paths: Vec<String> = check_extension(&mine).unwrap_err().into_iter().map(|i| i.path).collect();
    assert_eq!(paths, ["compare.entry", "compare.maxBytes"]);
}

#[test]
fn shipped_viewers_load_and_never_claim_the_same_format() {
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extensions");
    let store = ExtensionStore::load(&shipped, Path::new("khong-co"));
    assert!(store.problems().is_empty(), "{:?}", store.problems());
    let mut formats = Vec::new();
    for dir in fs::read_dir(&shipped).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir() && !p.ends_with("_sdk")) {
        formats.extend(check_extension(&dir).unwrap().extensions);
    }
    let all = formats.len();
    formats.sort();
    formats.dedup();
    assert_eq!(formats.len(), all, "hai trình xem có sẵn cùng khai báo một đuôi");
    for (ext, id) in [("rs", "savvy-code"), ("md", "savvy-markdown"), ("csv", "savvy-csv"), ("woff2", "savvy-font"), ("json", "savvy-json"), ("heic", "savvy-photo"), ("epub", "savvy-epub"), ("stl", "savvy-3d"), ("db", "savvy-sqlite"), ("eml", "savvy-email"), ("txt", "text")] {
        assert_eq!(store.viewer_for(ext).unwrap().id, id);
    }
    assert_eq!(store.comparer().unwrap().id, "savvy-compare");
}
