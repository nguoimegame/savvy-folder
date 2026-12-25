//! Cây dung lượng và bộ quét của Bản đồ.
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use sfe_core::error::ErrorCode;
use sfe_core::listing::Kind;
use sfe_core::space::{Space, SpaceEvent};
use tempfile::tempdir;

fn open(dir: &Path) -> (Arc<Space>, Receiver<SpaceEvent>) {
    let (tx, rx) = mpsc::channel();
    let space = Space::open(dir, move |e| {
        let _ = tx.send(e);
    });
    (space, rx)
}

/// Sự kiện kết thúc của lần quét, bỏ qua `Progress`.
fn last(rx: &Receiver<SpaceEvent>) -> SpaceEvent {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left).expect("không có sự kiện kết thúc") {
            SpaceEvent::Progress { .. } => {}
            event => return event,
        }
    }
}

fn scan(dir: &Path) -> (Arc<Space>, SpaceEvent) {
    let (space, rx) = open(dir);
    let event = last(&rx);
    (space, event)
}

fn scan_done(dir: &Path) -> Arc<Space> {
    let (space, event) = scan(dir);
    assert!(matches!(event, SpaceEvent::Done { .. }), "{event:?}");
    space
}

fn write(path: PathBuf, len: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![0u8; len]).unwrap();
}

fn totals(space: &Space, path: &Path) -> (u64, u64) {
    let row = space.row(space.find(path).unwrap()).unwrap();
    (row.size, row.files)
}

/// `a/b/1.bin` 1000 byte, `a/2.bin` 500, `3.bin` 7.
fn sample() -> tempfile::TempDir {
    let d = tempdir().unwrap();
    write(d.path().join(r"a\b\1.bin"), 1000);
    write(d.path().join(r"a\2.bin"), 500);
    write(d.path().join("3.bin"), 7);
    d
}

#[test]
fn sums_every_level() {
    let d = sample();
    let (space, event) = scan(d.path());
    let SpaceEvent::Done { files, bytes, unreadable, .. } = event else { panic!("{event:?}") };
    assert_eq!((bytes, files, unreadable), (1507, 3, 0));
    assert_eq!(totals(&space, d.path()), (1507, 3));
    assert_eq!(totals(&space, &d.path().join("a")), (1500, 2));
    assert_eq!(totals(&space, &d.path().join(r"a\b")), (1000, 1));
    assert!(space.is_complete());
    assert!(space.finished_ms().unwrap() > 0);

    let root = space.row(0).unwrap();
    assert_eq!(root.name, d.path().file_name().unwrap().to_str().unwrap());
    assert_eq!(root.kind, Kind::Folder);
    let file = space.row(space.find(&d.path().join(r"a\2.bin")).unwrap()).unwrap();
    assert_eq!((file.name.as_str(), file.ext.as_str(), file.kind), ("2.bin", "bin", Kind::File));
    assert_eq!((file.size, file.files, file.unreadable), (500, 1, false));
    assert!(file.modified_ms > 0);
    assert!(space.row(u32::MAX).is_none());
    assert!(space.path_of(u32::MAX).is_none());
}

#[test]
fn first_progress_follows_the_root_folder() {
    let d = sample();
    let (_space, rx) = open(d.path());
    let first = rx.recv_timeout(Duration::from_secs(30)).unwrap();
    let SpaceEvent::Progress { bytes, files, .. } = first else { panic!("{first:?}") };
    assert_eq!((bytes, files), (7, 1));
}

#[test]
fn does_not_follow_junctions() {
    let d = sample();
    common::junction(&d.path().join(r"a\loop"), d.path());
    let space = scan_done(d.path());
    assert_eq!(totals(&space, d.path()), (1507, 3));
    assert!(space.find(&d.path().join(r"a\loop")).is_none());
}

#[test]
fn finds_paths_ignoring_case() {
    let d = tempdir().unwrap();
    let root = d.path().join("x");
    write(root.join(r"a\b\Đà Lạt.txt"), 1);
    write(d.path().join(r"x2\a\f"), 1);
    let space = scan_done(&root);
    let found = space.find(&root.join(r"a\b"));
    assert!(found.is_some());
    assert_eq!(space.find(&root.join(r"A\B")), found);
    assert_eq!(space.find(&PathBuf::from(root.to_str().unwrap().to_uppercase()).join(r"a\b\")), found);
    assert_eq!(space.find(&PathBuf::from(format!("{}/a/b", root.display()))), found);
    assert!(space.find(&root.join(r"a\b\ĐÀ LẠT.TXT")).is_some());
    assert_eq!(space.find(&root), Some(0));
    assert_eq!(space.find(d.path()), None);
    assert_eq!(space.find(&d.path().join("x2")), None);
    assert_eq!(space.find(&d.path().join(r"x2\a")), None);
    assert_eq!(space.find(&root.join("không có")), None);
}

#[test]
fn counts_odd_and_long_names() {
    let d = tempdir().unwrap();
    let tail = PathBuf::from(format!(r"\\?\{}\tail.", d.path().display()));
    fs::create_dir(&tail).unwrap();
    fs::write(tail.join("f.bin"), [0u8; 10]).unwrap();
    let mut long = d.path().to_path_buf();
    while long.as_os_str().len() <= 300 {
        long.push("thu-muc-co-ten-that-dai-0123456789");
    }
    write(long.join("g.bin"), 10);

    let space = scan_done(d.path());
    assert_eq!(totals(&space, d.path()), (20, 2));
    for file in [d.path().join(r"tail.\f.bin"), long.join("g.bin")] {
        let id = space.find(&file).unwrap_or_else(|| panic!("không tìm thấy {file:?}"));
        assert_eq!(fs::read(space.path_of(id).unwrap()).unwrap().len(), 10, "{file:?}");
    }

    // Gốc có tên dễ nhầm, đến dưới dạng `\\?\` như Danh sách trả về.
    let inside = scan_done(&tail);
    assert_eq!(inside.row(0).unwrap().name, "tail.");
    assert_eq!(totals(&inside, &tail), (10, 1));
    assert_eq!(inside.find(&d.path().join(r"tail.\f.bin")), inside.find(&tail.join("f.bin")));
}

/// Cấm liệt kê thư mục đối với mọi người; gỡ lại khi ra khỏi phạm vi để xóa được thư mục tạm.
struct Denied(PathBuf);

impl Denied {
    fn new(dir: PathBuf) -> Self {
        icacls(&dir, &["/deny", "*S-1-1-0:(RD)"]);
        Self(dir)
    }
}

impl Drop for Denied {
    fn drop(&mut self) {
        icacls(&self.0, &["/remove:d", "*S-1-1-0"]);
    }
}

fn icacls(dir: &Path, args: &[&str]) {
    let done = std::process::Command::new("icacls").arg(dir).args(args).output().unwrap();
    assert!(done.status.success(), "icacls lỗi: {done:?}");
}

#[test]
fn unreadable_folder_is_marked_and_skipped() {
    let d = sample();
    write(d.path().join(r"kin\bi-mat"), 100);
    let _denied = Denied::new(d.path().join("kin"));
    let (space, event) = scan(d.path());
    let SpaceEvent::Done { bytes, unreadable, .. } = event else { panic!("{event:?}") };
    assert_eq!((bytes, unreadable), (1507, 1));
    assert!(space.row(space.find(&d.path().join("kin")).unwrap()).unwrap().unreadable);
    assert!(!space.row(0).unwrap().unreadable);
}

#[test]
fn missing_root_fails() {
    let d = tempdir().unwrap();
    let missing = d.path().join("không có");
    let (space, event) = scan(&missing);
    let SpaceEvent::Failed { error } = event else { panic!("{event:?}") };
    assert_eq!(error.code, ErrorCode::NotFound);
    assert!(!space.is_complete());
    // Không có gì để dùng lại.
    assert_eq!(space.find(&missing), None);
}

#[test]
fn relative_root_is_invalid() {
    let (_space, event) = scan(Path::new("tương đối"));
    let SpaceEvent::Failed { error } = event else { panic!("{event:?}") };
    assert_eq!(error.code, ErrorCode::Invalid);
}

fn wide_tree() -> tempfile::TempDir {
    let d = tempdir().unwrap();
    for i in 0..2000 {
        fs::create_dir_all(d.path().join(format!(r"{}\{i}", i % 20))).unwrap();
    }
    d
}

#[test]
fn stop_ends_the_scan() {
    let d = wide_tree();
    let (space, rx) = open(d.path());
    space.stop();
    let event = last(&rx);
    assert!(matches!(event, SpaceEvent::Stopped { .. }), "{event:?}");
    assert!(!space.is_complete());
    assert_eq!(space.finished_ms(), None);
    assert!(rx.recv_timeout(Duration::from_millis(500)).is_err(), "còn sự kiện sau khi dừng");
    space.stop();
    assert!(rx.try_recv().is_err(), "dừng lần hai không phát gì");
}

fn resubscribe(space: &Space) -> Receiver<SpaceEvent> {
    let (tx, rx) = mpsc::channel();
    space.subscribe(move |e| {
        let _ = tx.send(e);
    });
    rx
}

#[test]
fn subscribe_reports_a_finished_scan_to_the_new_listener() {
    let d = sample();
    let (space, rx) = open(d.path());
    let SpaceEvent::Done { version, .. } = last(&rx) else { panic!() };
    let new = resubscribe(&space);
    let event = new.try_recv().expect("subscribe phải phát ngay");
    let SpaceEvent::Done { version: again, files, bytes, unreadable } = event else { panic!("{event:?}") };
    assert_eq!((again, files, bytes, unreadable), (version, 3, 1507, 0));
    assert!(new.try_recv().is_err());
    // Người nghe cũ đã bị thay, kênh của nó đóng.
    assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
}

#[test]
fn subscribe_reports_a_stopped_scan() {
    let d = wide_tree();
    let (space, _rx) = open(d.path());
    space.stop();
    let event = resubscribe(&space).try_recv().unwrap();
    assert!(matches!(event, SpaceEvent::Stopped { .. }), "{event:?}");
}

#[test]
fn subscribe_reports_a_failed_root() {
    let d = tempdir().unwrap();
    let (space, _) = scan(&d.path().join("không có"));
    let event = resubscribe(&space).try_recv().unwrap();
    let SpaceEvent::Failed { error } = event else { panic!("{event:?}") };
    assert_eq!(error.code, ErrorCode::NotFound);
}
