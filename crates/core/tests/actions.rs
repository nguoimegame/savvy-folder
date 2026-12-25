mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{ai, junction};
use serde_json::{Value, json};
use sfe_core::access::Caller;
use sfe_core::action::{Action, ActionSpec, Registry, Risk};
use sfe_core::actions::{iso8601, refuse_cloud};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::settings::AiSettings;
use tempfile::{TempDir, tempdir};

fn root() -> (TempDir, PathBuf) {
    let d = tempdir().unwrap();
    let base = d.path().canonicalize().unwrap();
    let base = PathBuf::from(base.to_str().unwrap().trim_start_matches(r"\\?\"));
    (d, base)
}

fn run(id: &str, caller: &Caller, input: Value) -> Result<Value, SfeError> {
    Registry::standard().run(id, caller, input)
}

fn names(out: &Value) -> Vec<&str> {
    out["items"].as_array().unwrap().iter().map(|i| i["name"].as_str().unwrap()).collect()
}

#[test]
fn ai_is_off_by_default() {
    let off = Caller::Ai(AiSettings::default());
    for spec in Registry::standard().specs() {
        assert_eq!(run(spec.id, &off, json!({})).unwrap_err().code, ErrorCode::Disabled, "{}", spec.id);
    }
}

struct Delete;
impl Action for Delete {
    fn spec(&self) -> ActionSpec {
        ActionSpec { id: "delete", title: "Xóa", description: "Deletes a file.", risk: Risk::Change, input_schema: json!({"type": "object"}) }
    }
    fn run(&self, _: &Caller, _: Value) -> Result<Value, SfeError> {
        Ok(json!("đã xóa"))
    }
}

#[test]
fn change_actions_are_refused_for_ai() {
    let (_d, dir) = root();
    let mut registry = Registry::standard();
    registry.register(Box::new(Delete));
    assert_eq!(registry.run("delete", &ai(&[&dir]), json!({})).unwrap_err().code, ErrorCode::Disabled);
    assert!(registry.run("delete", &Caller::User, json!({})).is_ok());
}

#[test]
fn registry_computes_spec_once() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Counting(AtomicUsize);
    impl Action for Counting {
        fn spec(&self) -> ActionSpec {
            self.0.fetch_add(1, Ordering::Relaxed);
            ActionSpec {
                id: "counting",
                title: "Đếm",
                description: "Counts how many times spec is built.",
                risk: Risk::Read,
                input_schema: json!({"type": "object"}),
            }
        }
        fn run(&self, _: &Caller, _: Value) -> Result<Value, SfeError> {
            Ok(json!(self.0.load(Ordering::Relaxed)))
        }
    }

    let mut registry = Registry::standard();
    registry.register(Box::new(Counting(AtomicUsize::new(0))));
    let _ = registry.specs();
    let _ = registry.specs();
    assert_eq!(registry.run("counting", &Caller::User, json!({})).unwrap(), json!(1));
    let ai_on = Caller::Ai(AiSettings { enabled: true, roots: Vec::new() });
    assert_eq!(registry.run("counting", &ai_on, json!({})).unwrap(), json!(1));
}

#[test]
fn lists_roots_and_folders_with_paging() {
    let (_d, dir) = root();
    for name in ["b10.txt", "b2.txt", "a.txt"] {
        fs::write(dir.join(name), "x").unwrap();
    }
    fs::create_dir(dir.join("Thư mục")).unwrap();
    let caller = ai(&[&dir]);
    assert_eq!(run("list_roots", &caller, Value::Null).unwrap()["roots"], json!([dir]));
    let out = run("list_folder", &caller, json!({"path": dir, "offset": 1, "limit": 2})).unwrap();
    assert_eq!((out["total"].as_u64(), names(&out)), (Some(4), vec!["a.txt", "b2.txt"]));
    let first = &out["items"][0];
    assert_eq!((first["kind"].as_str(), first["size"].as_u64()), (Some("file"), Some(1)));
    assert_eq!(first["path"], json!(dir.join("a.txt")));
    assert!(first["modified"].as_str().unwrap().ends_with('Z'));
    let info = run("file_info", &caller, json!({"path": dir.join("Thư mục")})).unwrap();
    assert_eq!((info["kind"].as_str(), info["size"].is_null()), (Some("folder"), true));
}

#[test]
fn unknown_parameters_and_actions_are_errors() {
    let (_d, dir) = root();
    let caller = ai(&[&dir]);
    let typo = run("list_folder", &caller, json!({"path": dir, "limt": 2})).unwrap_err();
    assert_eq!(typo.code, ErrorCode::Invalid);
    assert_eq!(run("list_folder", &caller, json!({})).unwrap_err().code, ErrorCode::Invalid);
    assert_eq!(run("format_disk", &caller, json!({})).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn actions_refuse_paths_outside_roots() {
    let (_d, dir) = root();
    let inside = dir.join("in");
    fs::create_dir(&inside).unwrap();
    fs::write(dir.join("secret.txt"), "s").unwrap();
    let caller = ai(&[&inside]);
    let secret = dir.join("secret.txt");
    for (id, input) in [
        ("list_folder", json!({"path": dir})),
        ("file_info", json!({"path": secret})),
        ("read_text", json!({"path": secret})),
        ("find_by_name", json!({"root": dir, "query": "secret"})),
    ] {
        assert_eq!(run(id, &caller, input).unwrap_err().code, ErrorCode::OutsideScope, "{id}");
    }
}

#[test]
fn cloud_only_file_is_not_read() {
    assert_eq!(refuse_cloud(0x0040_0000).unwrap_err().code, ErrorCode::CloudOnly);
    assert!(refuse_cloud(0x20).is_ok());
}

fn read(dir: &Path, name: &str, extra: Value) -> Result<Value, SfeError> {
    let mut input = json!({"path": dir.join(name)});
    input.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    run("read_text", &ai(&[dir]), input)
}

#[test]
fn read_text_truncates() {
    let (_d, dir) = root();
    fs::write(dir.join("big.txt"), "a".repeat(100_000)).unwrap();
    let out = read(&dir, "big.txt", json!({})).unwrap();
    assert_eq!((out["truncated"].as_bool(), out["size"].as_u64()), (Some(true), Some(100_000)));
    assert_eq!(out["text"].as_str().unwrap().len(), 65_536);
    let rest = read(&dir, "big.txt", json!({"offset": 65_536, "max_bytes": 1_000_000})).unwrap();
    assert_eq!((rest["truncated"].as_bool(), rest["text"].as_str().unwrap().len()), (Some(false), 34_464));
}

#[test]
fn read_text_handles_cut_letters_and_old_encodings() {
    let (_d, dir) = root();
    fs::write(dir.join("v.txt"), "Đà Lạt").unwrap();
    assert_eq!(read(&dir, "v.txt", json!({"max_bytes": 7})).unwrap()["text"], "Đà L");
    assert_eq!(read(&dir, "v.txt", json!({"offset": 1})).unwrap()["text"], "à Lạt");
    fs::write(dir.join("old.txt"), [0xd0, 0x61]).unwrap();
    assert_eq!(read(&dir, "old.txt", json!({})).unwrap()["text"], "Đa");
    fs::write(dir.join("wide.txt"), [0xff, 0xfe, 0x10, 0x01, 0x61, 0x00]).unwrap();
    assert_eq!(read(&dir, "wide.txt", json!({})).unwrap()["text"], "Đa");
}

#[test]
fn read_text_rejects_binary() {
    let (_d, dir) = root();
    fs::write(dir.join("a.exe"), [b'M', b'Z', 0, 1, 2]).unwrap();
    assert_eq!(read(&dir, "a.exe", json!({})).unwrap_err().code, ErrorCode::Unsupported);
}

#[test]
fn find_ignores_accents_and_does_not_follow_junction_loop() {
    let (_d, dir) = root();
    fs::create_dir(dir.join("sâu")).unwrap();
    fs::write(dir.join("sâu/Hóa đơn.txt"), "x").unwrap();
    junction(&dir.join("sâu").join("vòng"), &dir);
    let out = run("find_by_name", &ai(&[&dir]), json!({"root": dir, "query": "hoa don"})).unwrap();
    assert_eq!((names(&out), out["stopped_early"].as_bool()), (vec!["Hóa đơn.txt"], Some(false)));
}

#[test]
fn find_stops_at_the_limit() {
    let (_d, dir) = root();
    for i in 0..5 {
        fs::write(dir.join(format!("x{i}")), "").unwrap();
    }
    let out = run("find_by_name", &ai(&[&dir]), json!({"root": dir, "query": "x", "limit": 2})).unwrap();
    assert_eq!((names(&out).len(), out["stopped_early"].as_bool()), (2, Some(true)));
}

#[test]
fn every_action_has_schema_and_description() {
    let specs = Registry::standard().specs();
    assert_eq!(specs.iter().map(|s| s.id).collect::<Vec<_>>(), ["list_roots", "list_folder", "file_info", "read_text", "find_by_name"]);
    for s in specs {
        assert!(s.description.len() > 20 && s.input_schema["type"] == "object", "{}", s.id);
        assert!(s.risk == Risk::Read);
    }
}

#[test]
fn dates_are_iso_8601() {
    assert_eq!(iso8601(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso8601(951_827_696_000), "2000-02-29T12:34:56Z");
}

#[test]
fn reading_a_file_in_pieces_loses_no_letters() {
    let d = tempfile::tempdir().unwrap();
    let text = "Đường dẫn ắ ộ 𝄞 ".repeat(20);
    let utf16: Vec<u8> = [0xff, 0xfe].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    std::fs::write(d.path().join("8.txt"), &text).unwrap();
    std::fs::write(d.path().join("16.txt"), utf16).unwrap();
    for (name, max) in [("8.txt", 7), ("8.txt", 1), ("16.txt", 7), ("16.txt", 6)] {
        let (mut joined, mut offset) = (String::new(), 0);
        for _ in 0..2000 {
            let page = sfe_core::action::Registry::standard()
                .run("read_text", &common::ai(&[d.path()]), serde_json::json!({ "path": d.path().join(name), "offset": offset, "max_bytes": max }))
                .unwrap();
            joined.push_str(page["text"].as_str().unwrap());
            if page["truncated"] == false {
                break;
            }
            let next = page["next_offset"].as_u64().expect("thiếu next_offset");
            assert!(next > offset, "{name} {max}: không tiến");
            offset = next;
        }
        assert_eq!(joined, text, "{name} {max}");
    }
}
