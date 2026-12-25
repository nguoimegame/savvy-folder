use std::fs;
use std::path::{Path, PathBuf};

use sfe_core::fileop::{Done, FileOp, MoveItem, Report, plan_undo};
use sfe_shell::{OpRequest, run_op};
use tempfile::tempdir;

fn run_with(ops: Vec<FileOp>, recycle_only: bool) -> Report {
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_sfe-shell-host"));
    run_op(&exe, &OpRequest { ops, owner: 0, recycle_only, silent: true }).unwrap()
}

fn run(op: FileOp) -> Report {
    let report = run_with(vec![op], false);
    assert!(report.error.is_none() && !report.aborted, "{report:?}");
    report
}

/// File thông tin mà Thùng rác giữ cạnh mỗi mục.
fn info_of(bin: &Path) -> PathBuf {
    let name = bin.file_name().unwrap().to_str().unwrap().replacen("$R", "$I", 1);
    bin.with_file_name(name)
}

/// Dọn những gì test đã đưa vào Thùng rác.
fn purge(report: &Report) {
    for done in &report.done {
        if let Done::Deleted { bin: Some(bin), .. } = done {
            let _ = fs::remove_dir_all(bin);
            let _ = fs::remove_file(bin);
            let _ = fs::remove_file(info_of(bin));
        }
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn renames_and_reports() {
    let d = tempdir().unwrap();
    let from = d.path().join("cũ.txt");
    fs::write(&from, "x").unwrap();
    let report = run(FileOp::Rename { path: from.clone(), name: "mới.txt".into() });
    let to = d.path().join("mới.txt");
    assert!(to.exists() && !from.exists());
    assert!(matches!(&report.done[..], [Done::Renamed { from: f, to: t, .. }] if *f == from && *t == to), "{report:?}");
}

#[test]
fn rename_to_existing_name_fails_and_keeps_both() {
    let d = tempdir().unwrap();
    let (a, b) = (d.path().join("a"), d.path().join("b"));
    fs::write(&a, "a").unwrap();
    fs::write(&b, "b").unwrap();
    let report = run_with(vec![FileOp::Rename { path: a.clone(), name: "b".into() }], false);
    assert!(report.error.unwrap().message.contains("Đã có"));
    assert!(report.done.is_empty());
    assert_eq!((read(&a), read(&b)), ("a".into(), "b".into()));
}

#[test]
fn rename_case_only() {
    let d = tempdir().unwrap();
    let a = d.path().join("a.txt");
    fs::write(&a, "x").unwrap();
    run(FileOp::Rename { path: a, name: "A.txt".into() });
    let names: Vec<_> = fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, ["A.txt"]);
}

#[test]
fn creates_folder_and_file() {
    let d = tempdir().unwrap();
    let dir: PathBuf = d.path().into();
    let folder = run(FileOp::NewFolder { dir: dir.clone(), name: "Thư mục mới".into() });
    let file = run(FileOp::NewFile { dir: dir.clone(), name: "Tệp mới.txt".into() });
    assert!(dir.join("Thư mục mới").is_dir());
    assert_eq!(read(&dir.join("Tệp mới.txt")), "");
    assert!(matches!(&folder.done[..], [Done::Created { .. }]), "{folder:?}");
    assert!(matches!(&file.done[..], [Done::Created { .. }]), "{file:?}");
}

#[test]
fn copy_keep_both_reports_the_new_name() {
    let d = tempdir().unwrap();
    let a = d.path().join("a.txt");
    fs::write(&a, "x").unwrap();
    let report = run(FileOp::Copy { paths: vec![a.clone()], dest: d.path().into(), keep_both: true });
    let [Done::Copied { to, replaced: false, .. }] = &report.done[..] else { panic!("{report:?}") };
    assert!(to != &a && to.exists() && a.exists());
}

#[test]
fn copy_over_existing_marks_replaced() {
    let d = tempdir().unwrap();
    let dest = d.path().join("dich");
    fs::create_dir(&dest).unwrap();
    let a = d.path().join("a");
    fs::write(&a, "mới").unwrap();
    fs::write(dest.join("a"), "cũ").unwrap();
    let report = run(FileOp::Copy { paths: vec![a], dest: dest.clone(), keep_both: false });
    assert!(matches!(&report.done[..], [Done::Copied { replaced: true, .. }]), "{report:?}");
    assert_eq!(read(&dest.join("a")), "mới");
}

#[test]
fn undo_after_merging_folders_keeps_preexisting_files() {
    let d = tempdir().unwrap();
    let (source, dest) = (d.path().join("a"), d.path().join("dich"));
    fs::create_dir_all(dest.join("a")).unwrap();
    fs::create_dir(&source).unwrap();
    fs::write(source.join("moi.txt"), "m").unwrap();
    fs::write(dest.join("a/cu.txt"), "c").unwrap();
    let report = run(FileOp::Copy { paths: vec![source], dest: dest.clone(), keep_both: false });
    let undo = plan_undo(&report.done);
    purge(&run_with(undo.ops, true));
    assert_eq!(read(&dest.join("a/cu.txt")), "c");
}

#[test]
fn move_reports_and_goes_back() {
    let d = tempdir().unwrap();
    let dest = d.path().join("dich");
    fs::create_dir(&dest).unwrap();
    let a = d.path().join("a");
    fs::write(&a, "x").unwrap();
    let report = run(FileOp::Move { items: vec![MoveItem { from: a.clone(), to_dir: dest.clone(), name: None }] });
    assert!(matches!(&report.done[..], [Done::Moved { from, to, .. }] if *from == a && *to == dest.join("a")), "{report:?}");
    run_with(plan_undo(&report.done).ops, true);
    assert_eq!(read(&a), "x");
}

#[test]
fn delete_then_restore_leaves_nothing_in_the_bin() {
    let d = tempdir().unwrap();
    let a = d.path().join("xóa tôi.txt");
    fs::write(&a, "x").unwrap();
    let report = run(FileOp::Delete { paths: vec![a.clone()] });
    let [Done::Deleted { from, bin: Some(bin) }] = &report.done[..] else { panic!("{report:?}") };
    assert_eq!(from, &a);
    assert!(!a.exists() && bin.exists());

    let undo = plan_undo(&report.done);
    let back = run_with(undo.ops, true);
    assert!(back.error.is_none(), "{back:?}");
    assert_eq!(read(&a), "x");
    assert!(!bin.exists() && !info_of(bin).exists(), "còn sót trong Thùng rác");
}

#[test]
fn missing_item_is_an_error() {
    let d = tempdir().unwrap();
    let report = run_with(vec![FileOp::Delete { paths: vec![d.path().join("không có")] }], false);
    assert!(report.error.is_some() && report.done.is_empty(), "{report:?}");
}
