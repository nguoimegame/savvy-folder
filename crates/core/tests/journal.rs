use std::fs;
use std::path::PathBuf;

use sfe_core::fileop::{Done, FileOp, Journal, MoveItem, outermost, plan_undo, stamp, stamp_moved};
use tempfile::{TempDir, tempdir};

fn file(d: &TempDir, name: &str, text: &str) -> PathBuf {
    let path = d.path().join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    path
}

fn copied(to: &PathBuf, replaced: bool) -> Done {
    Done::Copied { to: to.clone(), stamp: stamp(to).unwrap(), replaced }
}

#[test]
fn undo_rename() {
    let d = tempdir().unwrap();
    let to = file(&d, "moi.txt", "x");
    let done = Done::Renamed { from: d.path().join("cu.txt"), to: to.clone(), stamp: stamp(&to).unwrap() };
    let undo = plan_undo(&[done]);
    assert_eq!(undo.ops, vec![FileOp::Rename { path: to, name: "cu.txt".into() }]);
    assert_eq!(undo.skipped, 0);
}

#[test]
fn undo_copy_deletes_only_new_copies() {
    let d = tempdir().unwrap();
    let (a, b) = (file(&d, "a", "1"), file(&d, "b", "2"));
    let undo = plan_undo(&[copied(&a, false), copied(&b, true)]);
    assert_eq!(undo.ops, vec![FileOp::Delete { paths: vec![a] }]);
    assert_eq!((undo.overwritten, undo.skipped), (1, 0));
}

#[test]
fn skips_changed_file() {
    let d = tempdir().unwrap();
    let a = file(&d, "a", "1");
    let done = copied(&a, false);
    fs::write(&a, "đã sửa").unwrap();
    let undo = plan_undo(&[done]);
    assert_eq!(undo.ops, vec![]);
    assert_eq!(undo.skipped, 1);
}

#[test]
fn skips_copied_folder_that_gained_items() {
    let d = tempdir().unwrap();
    file(&d, "kho/a", "1");
    let folder = d.path().join("kho");
    let done = copied(&folder, false);
    assert_eq!(plan_undo(std::slice::from_ref(&done)).skipped, 0);
    file(&d, "kho/sau/b", "2");
    let undo = plan_undo(&[done]);
    assert_eq!((undo.ops.len(), undo.skipped), (0, 1));
}

#[test]
fn skips_missing_target() {
    let d = tempdir().unwrap();
    let a = file(&d, "a", "1");
    let moved = Done::Moved { from: d.path().join("cu/a"), to: a.clone(), stamp: stamp(&a).unwrap(), replaced: false };
    let gone = Done::Deleted { from: d.path().join("b"), bin: Some(d.path().join("$Rmat")) };
    fs::remove_file(&a).unwrap();
    let undo = plan_undo(&[moved, gone]);
    assert_eq!((undo.ops.len(), undo.skipped), (0, 2));
}

#[test]
fn moves_and_deleted_items_go_back() {
    let d = tempdir().unwrap();
    let a = file(&d, "dich/a", "1");
    let bin = file(&d, "bin/$R1", "2");
    let done = [
        Done::Moved { from: d.path().join("nguon/a"), to: a.clone(), stamp: stamp(&a).unwrap(), replaced: false },
        Done::Deleted { from: d.path().join("nguon/b"), bin: Some(bin.clone()) },
    ];
    let back = d.path().join("nguon");
    assert_eq!(
        plan_undo(&done).ops,
        vec![FileOp::Move {
            items: vec![
                MoveItem { from: a, to_dir: back.clone(), name: Some("a".into()) },
                MoveItem { from: bin, to_dir: back, name: Some("b".into()) },
            ]
        }]
    );
}

#[test]
fn replaced_move_is_counted_not_touched() {
    let d = tempdir().unwrap();
    let a = file(&d, "a", "1");
    let moved = Done::Moved { from: d.path().join("cu/a"), to: a.clone(), stamp: stamp(&a).unwrap(), replaced: true };
    let undo = plan_undo(&[moved]);
    assert_eq!((undo.ops.len(), undo.overwritten), (0, 1));
}

#[test]
fn nested_entries_collapse_into_parent() {
    let d = tempdir().unwrap();
    let inner = file(&d, "kho/a", "1");
    let folder = d.path().join("kho");
    let undo = plan_undo(&[copied(&inner, false), copied(&folder, false)]);
    assert_eq!(undo.ops, vec![FileOp::Delete { paths: vec![folder] }]);
}

#[test]
fn new_items_inside_a_merged_folder_are_still_undone() {
    let d = tempdir().unwrap();
    let inner = file(&d, "kho/moi", "1");
    let folder = d.path().join("kho");
    let undo = plan_undo(&[copied(&inner, false), copied(&folder, true)]);
    assert_eq!(undo.ops, vec![FileOp::Delete { paths: vec![inner] }]);
    assert_eq!(undo.overwritten, 1);
}

#[test]
fn permanent_delete_is_reported() {
    let undo = plan_undo(&[Done::Deleted { from: "Z:\\a".into(), bin: None }]);
    assert_eq!((undo.ops.len(), undo.permanent), (0, 1));
}

#[test]
fn journal_keeps_50_newest_and_returns_each_once() {
    let entry = |n: usize| vec![Done::Deleted { from: format!("C:\\{n}").into(), bin: None }];
    let mut journal = Journal::default();
    journal.push(Vec::new());
    assert!(journal.pop().is_none());
    (0..60).for_each(|n| journal.push(entry(n)));
    for n in (10..60).rev() {
        assert_eq!(journal.pop(), Some(entry(n)));
    }
    assert_eq!(journal.pop(), None);
}

#[test]
fn renamed_folder_is_undone_even_after_its_files_changed() {
    let d = tempdir().unwrap();
    file(&d, "moi/a", "1");
    let to = d.path().join("moi");
    let done = Done::Renamed { from: d.path().join("cu"), to: to.clone(), stamp: stamp_moved(&to).unwrap() };
    file(&d, "moi/b", "2");
    assert_eq!(plan_undo(&[done]).ops, vec![FileOp::Rename { path: to, name: "cu".into() }]);
}

#[test]
fn outermost_drops_items_inside_other_items() {
    let paths: Vec<PathBuf> = [r"C:\kho\a", r"C:\Kho", r"C:\khoa", r"C:\kho\sau\b"].iter().map(PathBuf::from).collect();
    assert_eq!(outermost(&paths), [PathBuf::from(r"C:\Kho"), PathBuf::from(r"C:\khoa")]);
}

#[test]
fn undone_commands_can_be_run_again_until_a_new_command() {
    let mut journal = Journal::default();
    let ops = vec![FileOp::NewFolder { dir: "C:\\x".into(), name: "a".into() }];
    let done = vec![Done::Created { path: "C:\\x\\a".into(), stamp: sfe_core::fileop::Stamp { dir: true, size: 0, modified: 0, digest: 0 } }];
    journal.record(ops.clone(), done.clone());
    let (ran, _) = journal.take().unwrap();
    journal.redo_push(ran);
    assert_eq!(journal.redo_pop(), Some(ops.clone()));
    // Làm lại không làm mất các lệnh còn chờ làm lại; lệnh mới thì làm mất.
    journal.redo_push(ops.clone());
    journal.replayed(ops.clone(), done.clone());
    assert_eq!(journal.redo_pop(), Some(ops.clone()));
    journal.redo_push(ops.clone());
    journal.record(ops, done);
    assert_eq!(journal.redo_pop(), None);
}
