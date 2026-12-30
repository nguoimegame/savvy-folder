use std::fs;
use std::path::{Path, PathBuf};

use sfe_core::fileop::{Done, FileOp, MoveItem, Report, plan_undo};
use sfe_shell::{OpRequest, run_op};
use sfe_core::path::plain;
use tempfile::TempDir;

/// Windows reports full paths, while the temp folder may use a short name (`RUNNER~1` on CI).
fn tempdir() -> std::io::Result<TempDir> {
    tempfile::tempdir_in(plain(&fs::canonicalize(std::env::temp_dir())?))
}

fn run_with(ops: Vec<FileOp>, recycle_only: bool) -> Report {
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_sfe-shell-host"));
    run_op(&exe, &OpRequest { ops, owner: 0, recycle_only, silent: true }).unwrap()
}

fn run(op: FileOp) -> Report {
    let report = run_with(vec![op], false);
    assert!(report.error.is_none() && !report.aborted, "{report:?}");
    report
}

/// Info file the Recycle Bin keeps next to each item.
fn info_of(bin: &Path) -> PathBuf {
    let name = bin.file_name().unwrap().to_str().unwrap().replacen("$R", "$I", 1);
    bin.with_file_name(name)
}

/// Cleans up what the test sent to the Recycle Bin.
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

fn moved(from: PathBuf, to_dir: &Path) -> FileOp {
    FileOp::Move { items: vec![MoveItem { from, to_dir: to_dir.into(), name: None }] }
}

fn undo(report: &Report) -> Report {
    run_with(plan_undo(&report.done).ops, true)
}

/// Selecting both a folder and files inside it (from search results). Children come first: putting
/// the parent first used to make Windows open a dialog even in silent mode.
#[test]
fn delete_folder_and_child_then_undo_restores_both() {
    let d = tempdir().unwrap();
    let kho = d.path().join("kho");
    fs::create_dir(&kho).unwrap();
    fs::write(kho.join("a"), "a").unwrap();
    fs::write(kho.join("b"), "b").unwrap();
    let report = run(FileOp::Delete { paths: vec![kho.join("a"), kho.clone()] });
    let back = undo(&report);
    purge(&report);
    assert!(back.error.is_none(), "{back:?}");
    assert_eq!((read(&kho.join("a")), read(&kho.join("b"))), ("a".into(), "b".into()));
}

#[test]
fn undo_a_move_that_merged_folders() {
    let d = tempdir().unwrap();
    let (source, dest) = (d.path().join("a"), d.path().join("dich"));
    fs::create_dir_all(dest.join("a")).unwrap();
    fs::create_dir(&source).unwrap();
    fs::write(source.join("moi.txt"), "m").unwrap();
    fs::write(dest.join("a/cu.txt"), "c").unwrap();
    let report = run(moved(source.clone(), &dest));
    let back = undo(&report);
    assert!(back.error.is_none(), "{back:?}");
    assert_eq!(read(&source.join("moi.txt")), "m");
    assert_eq!(read(&dest.join("a/cu.txt")), "c");
}

#[test]
fn undo_delete_recreates_a_missing_folder() {
    let d = tempdir().unwrap();
    let sub = d.path().join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(sub.join("x"), "x").unwrap();
    fs::write(d.path().join("y"), "y").unwrap();
    let report = run(FileOp::Delete { paths: vec![sub.join("x"), d.path().join("y")] });
    fs::remove_dir(&sub).unwrap();
    let back = undo(&report);
    purge(&report);
    assert!(back.error.is_none(), "{back:?}");
    assert_eq!((read(&sub.join("x")), read(&d.path().join("y"))), ("x".into(), "y".into()));
}

#[test]
fn refuses_a_destination_windows_would_misread() {
    let d = tempdir().unwrap();
    let exact = |name: &str| PathBuf::from(format!(r"\\?\{}\{name}", d.path().display()));
    fs::create_dir(exact("foo")).unwrap();
    fs::create_dir(exact("foo.")).unwrap();
    let dest = d.path().join("foo.");
    let report = run_with(vec![FileOp::NewFile { dir: dest, name: "moi.txt".into() }], false);
    let wrong = exact("foo").join("moi.txt").exists();
    fs::remove_dir_all(exact("foo.")).unwrap();
    assert!(!wrong && report.error.is_some() && report.done.is_empty(), "{report:?}");
}

/// Network paths have no Recycle Bin. Skip when the machine cannot open the admin share.
#[test]
fn undo_skips_only_what_has_no_recycle_bin() {
    let d = tempdir().unwrap();
    let (near, far) = (d.path().join("gan"), d.path().join("xa"));
    fs::write(&near, "n").unwrap();
    fs::write(&far, "x").unwrap();
    let text = far.to_str().unwrap();
    let unc = PathBuf::from(format!(r"\\localhost\{}$\{}", &text[..1], &text[3..]));
    if !unc.exists() {
        eprintln!("bỏ qua: không mở được {}", unc.display());
        return;
    }
    let report = run_with(vec![FileOp::Delete { paths: vec![unc, near.clone()] }], true);
    purge(&report);
    assert!(report.error.is_none() && !report.aborted, "{report:?}");
    assert!(far.exists(), "không được xóa vĩnh viễn");
    assert!(!near.exists(), "mục còn lại vẫn phải được xử lý");
}

#[test]
fn destroy_removes_without_the_recycle_bin() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("bo.txt");
    std::fs::write(&a, "x").unwrap();
    let report = run(FileOp::Destroy { paths: vec![a.clone()] });
    assert!(report.error.is_none(), "{:?}", report.error);
    assert!(!a.exists());
    assert!(matches!(report.done.as_slice(), [Done::Deleted { bin: None, .. }]), "{:?}", report.done);
}

#[test]
fn new_file_from_a_template_is_a_copy_with_the_new_name() {
    let d = tempfile::tempdir().unwrap();
    let from = d.path().join("mau.docx");
    std::fs::write(&from, "mẫu").unwrap();
    let report = run(FileOp::Template { from, dir: d.path().into(), name: "Mới.docx".into() });
    assert!(report.error.is_none(), "{:?}", report.error);
    assert_eq!(std::fs::read_to_string(d.path().join("Mới.docx")).unwrap(), "mẫu");
    assert!(matches!(report.done.as_slice(), [Done::Copied { replaced: false, .. }]), "{:?}", report.done);
}
