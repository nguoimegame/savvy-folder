//! Bản đồ tự cập nhật khi file thay đổi.
mod common;

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use sfe_core::error::ErrorCode;
use sfe_core::space::{Space, SpaceEvent, TileRequest};
use tempfile::{TempDir, tempdir};

const WAIT: Duration = Duration::from_secs(5);
const QUIET: Duration = Duration::from_secs(1);

/// Cây đang mở trong một test; ngừng theo dõi khi test xong.
struct Opened {
    space: Arc<Space>,
    rx: Receiver<SpaceEvent>,
}

impl Drop for Opened {
    fn drop(&mut self) {
        self.space.suspend();
    }
}

fn open(dir: &Path) -> Opened {
    let (tx, rx) = mpsc::channel();
    let space = Space::open(dir, move |e| {
        let _ = tx.send(e);
    });
    Opened { space, rx }
}

impl Opened {
    /// Sự kiện đầu tiên không phải `Progress`.
    fn next(&self, wait: Duration) -> Result<SpaceEvent, RecvTimeoutError> {
        let deadline = Instant::now() + wait;
        loop {
            match self.rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
                SpaceEvent::Progress { .. } => {}
                event => return Ok(event),
            }
        }
    }

    /// Chờ `Changed` cho tới khi tổng đúng bằng mong đợi; trả về mọi `ids` đã nhận.
    fn changed_to(&self, bytes: u64, files: u64) -> Vec<u32> {
        let deadline = Instant::now() + WAIT;
        let mut all = Vec::new();
        let mut seen = None;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let event = self.next(left).unwrap_or_else(|_| panic!("chờ {bytes} byte, {files} file; cuối cùng: {seen:?}"));
            let SpaceEvent::Changed { files: f, bytes: b, ids, version, .. } = event else { panic!("{event:?}") };
            all.extend(ids);
            seen = Some((b, f, version));
            if (b, f) == (bytes, files) {
                let root = self.space.row(0).unwrap();
                assert_eq!((root.size, root.files), (bytes, files));
                return all;
            }
        }
    }

    fn id(&self, path: &Path) -> u32 {
        self.space.find(path).unwrap_or_else(|| panic!("không thấy {path:?}"))
    }

    fn totals(&self, path: &Path) -> (u64, u64) {
        let row = self.space.row(self.id(path)).unwrap();
        (row.size, row.files)
    }

    fn unreadable(&self) -> u32 {
        let (tx, rx) = mpsc::channel();
        self.space.subscribe(move |e| {
            let _ = tx.send(e);
        });
        match rx.try_recv().unwrap() {
            SpaceEvent::Done { unreadable, .. } => unreadable,
            event => panic!("{event:?}"),
        }
    }

    fn tiles_error(&self, focus: u32) -> ErrorCode {
        let request = TileRequest { focus, width: 400.0, height: 300.0, depth: 3, filter: String::new() };
        self.space.tiles(&request).map(|_| ()).expect_err("phải báo lỗi").code
    }
}

fn scanned(dir: &Path) -> Opened {
    let opened = open(dir);
    let event = opened.next(Duration::from_secs(30)).unwrap();
    assert!(matches!(event, SpaceEvent::Done { .. }), "{event:?}");
    opened
}

fn write(path: PathBuf, len: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![0u8; len]).unwrap();
}

/// Gốc `root` có `a/b/1.bin` 1000 byte và `3.bin` 7 byte; bên cạnh nó là chỗ để chuyển vào, ra.
fn sample() -> (TempDir, PathBuf) {
    let d = tempdir().unwrap();
    let root = d.path().join("root");
    write(root.join(r"a\b\1.bin"), 1000);
    write(root.join("3.bin"), 7);
    (d, root)
}

#[test]
fn adding_resizing_and_deleting_a_file() {
    let (_d, root) = sample();
    let map = scanned(&root);
    let (b, old) = (map.id(&root.join(r"a\b")), map.id(&root.join(r"a\b\1.bin")));

    write(root.join(r"a\b\2.bin"), 100);
    assert!(map.changed_to(1107, 3).contains(&b));
    assert_eq!(map.totals(&root.join("a")), (1100, 2));

    // Đổi cỡ: nút giữ nguyên `id`.
    write(root.join(r"a\b\1.bin"), 400);
    assert!(map.changed_to(507, 3).contains(&b));
    assert_eq!(map.id(&root.join(r"a\b\1.bin")), old);

    fs::remove_file(root.join(r"a\b\1.bin")).unwrap();
    assert!(map.changed_to(107, 2).contains(&b));
    assert!(map.space.row(old).is_none());
    assert!(map.space.path_of(old).is_none());
    assert_eq!(map.id(&root.join(r"a\b")), b);
}

#[test]
fn a_folder_moved_in_is_counted_whole() {
    let (d, root) = sample();
    write(d.path().join(r"ngoài\x\y\4.bin"), 30);
    write(d.path().join(r"ngoài\5.bin"), 3);
    let map = scanned(&root);
    fs::rename(d.path().join("ngoài"), root.join(r"a\vào")).unwrap();
    assert!(map.changed_to(1040, 4).contains(&map.id(&root.join("a"))));
    assert_eq!(map.totals(&root.join(r"a\vào")), (33, 2));
    assert_eq!(map.totals(&root.join(r"a\vào\x\y")), (30, 1));

    // Thay đổi bên trong phần vừa thêm cũng được theo dõi.
    write(root.join(r"a\vào\x\y\6.bin"), 10);
    assert!(map.changed_to(1050, 5).contains(&map.id(&root.join(r"a\vào\x\y"))));

    fs::rename(root.join(r"a\vào"), d.path().join("ra")).unwrap();
    map.changed_to(1007, 2);
}

#[test]
fn renaming_keeps_the_totals() {
    let (_d, root) = sample();
    let map = scanned(&root);
    let old = map.id(&root.join(r"a\b"));
    fs::rename(root.join(r"a\b"), root.join(r"a\c")).unwrap();
    map.changed_to(1007, 2);
    assert!(map.space.row(old).is_none());
    assert!(map.space.find(&root.join(r"a\b")).is_none());
    assert_eq!(map.totals(&root.join(r"a\c")), (1000, 1));

    // Chỉ đổi hoa thường thì tên hiện ra cũng phải đổi.
    fs::rename(root.join("3.bin"), root.join("3.BIN")).unwrap();
    map.changed_to(1007, 2);
    assert_eq!(map.space.row(map.id(&root.join("3.bin"))).unwrap().name, "3.BIN");
}

/// `id` cũ không bao giờ trỏ sang mục khác, kể cả khi chỉ đổi hoa thường.
#[test]
fn renamed_items_get_a_new_id() {
    let (_d, root) = sample();
    let opened = scanned(&root);
    let space = &opened.space;
    write(root.join(r"dir\a.txt"), 0);
    let wait_for = |path: PathBuf, old: Option<u32>| {
        let deadline = Instant::now() + WAIT;
        loop {
            match space.find(&path) {
                Some(id) if Some(id) != old => return id,
                _ => assert!(Instant::now() < deadline, "{path:?}"),
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let first = wait_for(root.join(r"dir\a.txt"), None);
    fs::rename(root.join(r"dir\a.txt"), root.join(r"dir\A.TXT")).unwrap();
    let second = wait_for(root.join(r"dir\A.TXT"), Some(first));
    assert!(second > first && space.path_of(first).is_none());
    fs::rename(root.join("dir"), root.join("moved")).unwrap();
    let third = wait_for(root.join(r"moved\A.TXT"), None);
    assert!(third > second && space.path_of(second).is_none());
}

#[test]
fn deleting_the_focused_folder_reports_not_found() {
    let (_d, root) = sample();
    let map = scanned(&root);
    let (a, b) = (map.id(&root.join("a")), map.id(&root.join(r"a\b")));
    fs::remove_dir_all(root.join("a")).unwrap();
    map.changed_to(7, 1);
    assert_eq!(map.tiles_error(a), ErrorCode::NotFound);
    assert_eq!(map.tiles_error(b), ErrorCode::NotFound);
}

#[test]
fn deleting_the_root_fails_the_map() {
    let (_d, root) = sample();
    let map = scanned(&root);
    fs::remove_dir_all(&root).unwrap();
    let error = loop {
        match map.next(WAIT).unwrap() {
            SpaceEvent::Changed { .. } => {}
            SpaceEvent::Failed { error } => break error,
            event => panic!("{event:?}"),
        }
    };
    assert_eq!(error.code, ErrorCode::NotFound);
    assert_eq!(map.tiles_error(0), ErrorCode::NotFound);
    assert!(!map.space.is_complete());
    assert!(map.space.find(&root).is_none());
}

#[test]
fn suspend_silences_and_resume_listens_again() {
    let (_d, root) = sample();
    let map = scanned(&root);
    map.space.suspend();
    assert!(map.space.is_complete());
    write(root.join(r"a\4.bin"), 10);
    assert!(map.next(QUIET).is_err(), "còn sự kiện sau suspend");

    map.space.resume();
    write(root.join(r"a\5.bin"), 20);
    // Đọc lại cả thư mục nên thấy luôn file thêm lúc ngừng theo dõi.
    map.changed_to(1037, 4);

    // Gọi thừa không sinh luồng thứ hai.
    map.space.resume();
    map.space.suspend();
    map.space.suspend();
    write(root.join(r"a\6.bin"), 1);
    assert!(map.next(QUIET).is_err());
}

#[test]
fn resume_reports_a_root_deleted_meanwhile() {
    let (_d, root) = sample();
    let map = scanned(&root);
    map.space.suspend();
    fs::remove_dir_all(&root).unwrap();
    map.space.resume();
    let event = map.next(WAIT).unwrap();
    assert!(matches!(&event, SpaceEvent::Failed { error } if error.code == ErrorCode::NotFound), "{event:?}");
}

#[test]
fn resume_reports_a_root_replaced_meanwhile() {
    let (d, root) = sample();
    let map = scanned(&root);
    map.space.suspend();
    fs::rename(&root, d.path().join("chỗ khác")).unwrap();
    write(root.join("mới.bin"), 5);
    map.space.resume();
    let event = map.next(WAIT).unwrap();
    assert!(matches!(&event, SpaceEvent::Failed { error } if error.code == ErrorCode::NotFound), "{event:?}");
    assert!(map.space.row(0).is_none());
}

fn wide_tree() -> TempDir {
    let d = tempdir().unwrap();
    for i in 0..2000 {
        fs::create_dir_all(d.path().join(format!(r"{}\{i}", i % 20))).unwrap();
    }
    d
}

#[test]
fn suspend_during_a_scan_returns_quickly() {
    let d = wide_tree();
    let map = open(d.path());
    let start = Instant::now();
    map.space.suspend();
    assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
    let event = map.next(Duration::ZERO).unwrap();
    assert!(matches!(event, SpaceEvent::Stopped { .. }), "{event:?}");
    // Mọi luồng đã xong: chỉ test này còn giữ cây.
    assert_eq!(Arc::strong_count(&map.space), 1);

    // Cây dở dang không theo dõi lại được.
    map.space.resume();
    write(d.path().join("f"), 1);
    assert!(map.next(QUIET).is_err());
}

#[test]
fn changes_during_the_scan_are_counted_after_done() {
    let d = wide_tree();
    let map = open(d.path());
    // Sự kiện đầu tiên: gốc đã đọc, nên file mới ở gốc chỉ có thể được thấy nhờ theo dõi.
    let first = map.rx.recv_timeout(WAIT).unwrap();
    assert!(matches!(first, SpaceEvent::Progress { .. }), "{first:?}");
    write(d.path().join("mới.bin"), 50);
    let event = map.next(Duration::from_secs(30)).unwrap();
    assert!(matches!(event, SpaceEvent::Done { files: 0, bytes: 0, .. }), "{event:?}");
    assert!(map.changed_to(50, 1).contains(&0));
}

#[test]
fn unreadable_folders_are_recounted() {
    let (_d, root) = sample();
    write(root.join(r"kín\bí mật"), 100);
    let denied = common::Denied::new(root.join("kín"));
    let map = scanned(&root);
    assert_eq!(map.unreadable(), 1);
    drop(denied);
    // `unreadable` đã thay người nghe, nên chờ bằng cách hỏi lại.
    let deadline = Instant::now() + WAIT;
    while map.unreadable() != 0 {
        assert!(Instant::now() < deadline, "vẫn còn thư mục không đọc được");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(map.totals(&root.join("kín")), (100, 1));
    assert!(!map.space.row(map.id(&root.join("kín"))).unwrap().unreadable);
}

#[test]
fn removing_an_unreadable_folder_lowers_the_count() {
    let (d, root) = sample();
    fs::create_dir_all(root.join(r"a\kín")).unwrap();
    let denied = common::Denied::new(root.join(r"a\kín"));
    let map = scanned(&root);
    assert_eq!(map.unreadable(), 1);
    // Chuyển đi khi vẫn còn bị cấm đọc, để số đếm chỉ giảm nhờ việc gỡ khỏi cây.
    fs::rename(root.join("a"), d.path().join("ra")).unwrap();
    let deadline = Instant::now() + WAIT;
    let mut left = map.unreadable();
    while left != 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
        left = map.unreadable();
    }
    // Trả về chỗ cũ trước khi kiểm tra, để `denied` luôn gỡ được quyền.
    fs::rename(d.path().join("ra"), root.join("a")).unwrap();
    drop(denied);
    assert_eq!(left, 0);
}

#[test]
fn refresh_reads_the_folder_again() {
    let (_d, root) = sample();
    let map = scanned(&root);
    // Xếp yêu cầu khi đang ngừng theo dõi: chỉ `refresh` mới có thể tìm ra thay đổi.
    map.space.suspend();
    write(root.join(r"a\b\2.bin"), 100);
    write(root.join(r"a\4.bin"), 10);
    let b = map.id(&root.join(r"a\b"));
    map.space.refresh(b);
    map.space.refresh(u32::MAX);
    map.space.resume();
    let ids = map.changed_to(1117, 4);
    assert!(ids.contains(&b) && ids.contains(&map.id(&root.join("a"))), "{ids:?}");
    map.space.refresh(b);
    assert!(map.next(QUIET).is_err(), "không có gì đổi thì không phát sự kiện");
}

/// Đường dẫn gốc cũng có thể mang tên ngắn, như thư mục tạm `RUNNER~1` trên máy CI.
#[test]
fn changes_made_through_a_short_name_are_found_under_a_short_root() {
    let (d, root) = sample();
    let long_root = d.path().join("gốc có tên rất dài");
    fs::rename(&root, &long_root).unwrap();
    let dir = long_root.join(r"a\thư mục có tên dài");
    write(dir.join("1.bin"), 1);
    let short_of = |path: &Path| {
        let quoted = format!("for %I in (\"{}\") do @echo %~snxI", path.display());
        let out = std::process::Command::new("cmd").arg("/c").raw_arg(quoted).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    };
    let (short_root, short_dir) = (short_of(&long_root), short_of(&dir));
    if ![&short_root, &short_dir].iter().all(|s| s.is_ascii() && s.contains('~')) {
        return; // Ổ này không tạo tên ngắn.
    }
    let root = d.path().join(short_root);
    let map = scanned(&root);
    write(root.join("a").join(short_dir).join("2.bin"), 10);
    assert!(map.changed_to(1018, 4).contains(&map.id(&root.join(r"a\thư mục có tên dài"))));
}

#[test]
fn changes_made_through_a_short_name_are_found() {
    let (_d, root) = sample();
    let dir = root.join(r"a\thư mục có tên dài");
    write(dir.join("1.bin"), 1);
    let quoted = format!("for %I in (\"{}\") do @echo %~snxI", dir.display());
    let out = std::process::Command::new("cmd").arg("/c").raw_arg(quoted).output().unwrap();
    let short = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    println!("tên ngắn: {short}");
    if !short.is_ascii() || !short.contains('~') {
        return; // Ổ này không tạo tên ngắn.
    }
    let map = scanned(&root);
    write(root.join("a").join(short).join("2.bin"), 10);
    assert!(map.changed_to(1018, 4).contains(&map.id(&dir)));
}

#[test]
fn a_folder_swapped_for_another_is_read_again() {
    let d = tempdir().unwrap();
    let root = d.path().join("root");
    write(root.join(r"app\old.bin"), 1000);
    write(root.join(r"app.new\new.bin"), 5);
    write(d.path().join(r"ngoài\other.bin"), 7);
    let map = scanned(&root);
    let old = map.id(&root.join(r"app\old.bin"));
    // Cách trình cập nhật thay một thư mục.
    fs::rename(root.join("app"), root.join("app.bak")).unwrap();
    fs::rename(root.join("app.new"), root.join("app")).unwrap();
    map.changed_to(1005, 2);
    assert_eq!(map.totals(&root.join("app")), (5, 1));
    assert_eq!(map.totals(&root.join("app.bak")), (1000, 1));
    assert!(map.space.row(old).is_none());
    assert!(map.space.find(&root.join(r"app\new.bin")).is_some());

    // Thay bằng một thư mục từ ngoài vào.
    fs::rename(root.join("app.bak"), d.path().join("ra")).unwrap();
    fs::rename(d.path().join("ngoài"), root.join("app.bak")).unwrap();
    map.changed_to(12, 2);
    assert_eq!(map.totals(&root.join("app.bak")), (7, 1));
}

#[test]
fn a_root_moved_away_fails_the_map() {
    let (d, root) = sample();
    let map = scanned(&root);
    // Chờ hết các thông báo muộn của `sample`, vì chúng cũng làm lộ ra việc gốc đã mất.
    assert!(map.next(QUIET).is_err());
    fs::rename(&root, d.path().join("chỗ khác")).unwrap();
    let event = map.next(WAIT).unwrap();
    assert!(matches!(&event, SpaceEvent::Failed { error } if error.code == ErrorCode::NotFound), "{event:?}");
    assert!(map.space.row(0).is_none() && !map.space.is_complete());
}

#[test]
fn a_root_replaced_by_another_folder_fails_the_map() {
    let (d, root) = sample();
    let map = scanned(&root);
    // Chờ hết các thông báo muộn của `sample`, vì chúng cũng làm lộ ra việc gốc đã mất.
    assert!(map.next(QUIET).is_err());
    fs::rename(&root, d.path().join("chỗ khác")).unwrap();
    fs::create_dir(&root).unwrap();
    let event = map.next(WAIT).unwrap();
    assert!(matches!(&event, SpaceEvent::Failed { error } if error.code == ErrorCode::NotFound), "{event:?}");
}

#[test]
fn changed_carries_the_unreadable_count() {
    let (_d, root) = sample();
    write(root.join(r"kín\bí mật"), 100);
    let denied = common::Denied::new(root.join("kín"));
    let map = scanned(&root);
    write(root.join("4.bin"), 1);
    let event = map.next(WAIT).unwrap();
    let one = matches!(event, SpaceEvent::Changed { unreadable: 1, bytes: 1008, .. });
    drop(denied);
    assert!(one, "{event:?}");
    let event = map.next(WAIT).unwrap();
    assert!(matches!(event, SpaceEvent::Changed { unreadable: 0, bytes: 1108, .. }), "{event:?}");
}
