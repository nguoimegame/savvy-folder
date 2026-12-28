//! cargo test -p sfe-core --release --test perf -- --ignored --nocapture

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use sfe_core::listing::{ListEvent, Listing, SortKey, View};
use sfe_core::space::{Space, SpaceEvent, TileRequest};

const COUNT: usize = 100_000;

/// Tạo một lần rồi dùng lại, nằm cạnh thư mục build.
fn fixtures() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).parent().unwrap().join("fixtures").join("100k");
    let done = dir.parent().unwrap().join("100k.done");
    if done.exists() {
        return dir;
    }
    fs::create_dir_all(&dir).unwrap();
    std::thread::scope(|s| {
        for t in 0..8 {
            let dir = &dir;
            s.spawn(move || {
                for i in (t..COUNT).step_by(8) {
                    fs::File::create(dir.join(format!("Tài liệu báo cáo {i}.docx"))).unwrap();
                }
            });
        }
    });
    fs::write(done, b"").unwrap();
    dir
}

/// Trả về (thời gian đến kết quả đầu, đến khi xong).
fn read_once(dir: &Path) -> (std::sync::Arc<Listing>, Duration, Duration) {
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    let listing = Listing::open(dir, View::default(), move |e| {
        let _ = tx.send(e);
    });
    let mut first = None;
    loop {
        let event = rx.recv_timeout(Duration::from_secs(120)).expect("no event");
        first.get_or_insert_with(|| start.elapsed());
        match event {
            ListEvent::Progress { .. } | ListEvent::Changed { .. } => {}
            ListEvent::Done { total, .. } => {
                assert_eq!(total as usize, COUNT);
                return (listing, first.unwrap(), start.elapsed());
            }
            ListEvent::Failed { error } => panic!("{error}"),
        }
    }
}

#[test]
#[ignore = "tạo 100.000 file; chạy với --release"]
fn hundred_thousand_files() {
    let dir = fixtures();
    read_once(&dir); // làm ấm cache của Windows
    let (listing, first_progress, done) = read_once(&dir);
    let start = Instant::now();
    listing.set_view(View { key: SortKey::Modified, desc: true, ..View::default() });
    let set_view_time = start.elapsed();
    let start = Instant::now();
    let page = listing.page(50_000, 200);
    let page_time = start.elapsed();
    println!("first={first_progress:?} done={done:?} set_view={set_view_time:?} page={page_time:?}");
    assert_eq!(page.rows.len(), 200);
    assert!(first_progress < Duration::from_millis(50));
    assert!(done < Duration::from_millis(1500));
    assert!(set_view_time < Duration::from_millis(100));
}

/// Trả về cây đã quét xong và thời gian quét.
fn scan_once(dir: &Path) -> (std::sync::Arc<Space>, Duration) {
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    let space = Space::open(dir, move |e| {
        let _ = tx.send(e);
    });
    loop {
        match rx.recv_timeout(Duration::from_secs(120)).expect("no event") {
            SpaceEvent::Progress { .. } => {}
            SpaceEvent::Done { files, .. } => {
                assert_eq!(files as usize, COUNT);
                return (space, start.elapsed());
            }
            event => panic!("{event:?}"),
        }
    }
}

#[test]
#[ignore = "tạo 100.000 file; chạy với --release"]
fn space_map_hundred_thousand_files() {
    let dir = fixtures();
    scan_once(&dir); // làm ấm cache của Windows
    let (space, scan_time) = scan_once(&dir);
    println!("scan={scan_time:?}");
    // File mẫu dài 0 byte nên không có ô: đây là phần duyệt cây và lọc tên.
    // Phần chia ô được đo ở `layout.rs` trên cây có dung lượng.
    for filter in ["", "*.docx"] {
        let request = TileRequest { focus: 0, width: 1200.0, height: 700.0, depth: 3, filter: filter.into() };
        let start = Instant::now();
        let map = space.tiles(&request).unwrap();
        let tiles_time = start.elapsed();
        println!("filter={filter:?} tiles={} time={tiles_time:?}", map.tiles.len());
        assert_eq!(map.focus.files as usize, COUNT);
        assert!(tiles_time < Duration::from_millis(50));
    }
}
