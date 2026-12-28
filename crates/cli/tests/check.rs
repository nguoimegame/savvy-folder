use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use tempfile::tempdir;

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

fn sfe(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfe")).args(args).output().unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8(out.stdout).unwrap())
}

fn check(kind: &str, path: &Path) -> (i32, String) {
    sfe(&[kind, "check", path.to_str().unwrap()])
}

#[test]
fn builtin_extensions_and_themes_pass() {
    for dir in ["extensions/text", "extensions/image"] {
        let (code, out) = check("ext", &repo(dir));
        assert!(code == 0 && out.starts_with("Hợp lệ"), "{dir}: {code} {out}");
    }
    for file in fs::read_dir(repo("themes")).unwrap().map(|e| e.unwrap().path()) {
        let (code, out) = check("theme", &file);
        assert!(code == 0 && out.starts_with("Hợp lệ"), "{}: {code} {out}", file.display());
    }
}

#[test]
fn broken_manifest_reports_every_issue() {
    let d = tempdir().unwrap();
    let dir = d.path().join("xem-csv");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("manifest.json"), r#"{"api":2,"id":"Xem","name":"C","version":"1","extensions":["csv"],"maxBytes":1}"#).unwrap();
    let (code, out) = sfe(&["ext", "check", dir.to_str().unwrap(), "--json"]);
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, report["ok"].as_bool()), (1, Some(false)));
    let paths: Vec<&str> = report["issues"].as_array().unwrap().iter().map(|i| i["path"].as_str().unwrap()).collect();
    assert_eq!(paths, ["api", "id", "entry"]);
}

#[test]
fn missing_and_broken_theme_files_exit_1() {
    let d = tempdir().unwrap();
    assert_eq!(check("theme", &d.path().join("không có.json")).0, 1);
    fs::write(d.path().join("a.json"), "{").unwrap();
    assert_eq!(check("theme", &d.path().join("a.json")).0, 1);
}

#[test]
fn unknown_command_exits_2() {
    assert_eq!(sfe(&["xoa-het"]).0, 2);
    assert_eq!(sfe(&[]).0, 2);
}

#[test]
fn published_schemas_match_the_code() {
    for (kind, file) in [("theme", "docs/extending/theme.schema.json"), ("manifest", "docs/extending/manifest.schema.json")] {
        let (code, out) = sfe(&["schema", kind]);
        assert_eq!(code, 0);
        let published: Value = serde_json::from_str(&fs::read_to_string(repo(file)).unwrap()).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), published, "chạy `sfe schema {kind} > {file}`");
    }
}

#[test]
fn reserved_ids_fail_the_check_like_they_fail_in_the_app() {
    let d = tempdir().unwrap();
    let dir = d.path().join("text");
    fs::create_dir(&dir).unwrap();
    for file in ["manifest.json", "index.html", "main.js"] {
        fs::copy(repo("extensions/text").join(file), dir.join(file)).unwrap();
    }
    let (code, out) = check("ext", &dir);
    assert!(code == 1 && out.starts_with("id:"), "{code} {out}");

    let theme = d.path().join("a.json");
    let mine = fs::read_to_string(repo("themes/light.json")).unwrap().replace("\"Sáng\"", "\"Của tôi\"");
    fs::write(&theme, mine).unwrap();
    let (code, out) = check("theme", &theme);
    assert!(code == 1 && out.starts_with("id:"), "{code} {out}");
}
