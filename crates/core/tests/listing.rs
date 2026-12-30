use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use sfe_core::error::ErrorCode;
use sfe_core::listing::{ListEvent, Listing, Properties, SortKey, View};
use tempfile::tempdir;

fn open_events(dir: &Path, view: View) -> (Arc<Listing>, ListEvent) {
    let (tx, rx) = mpsc::channel();
    let listing = Listing::open(dir, view, move |e| {
        let _ = tx.send(e);
    });
    loop {
        match rx.recv_timeout(Duration::from_secs(20)).expect("no final event") {
            ListEvent::Progress { .. } => {}
            last => return (listing, last),
        }
    }
}

fn open_wait(dir: &Path, view: View) -> Arc<Listing> {
    let (listing, last) = open_events(dir, view);
    assert!(matches!(last, ListEvent::Done { .. }), "{last:?}");
    listing
}

fn names(l: &Listing) -> Vec<String> {
    l.page(0, 500).rows.into_iter().map(|r| r.name).collect()
}

fn touch(dir: &Path, names: &[&str]) {
    for n in names {
        fs::write(dir.join(n), b"x").unwrap();
    }
}

#[test]
fn sorts_naturally_folders_first() {
    let d = tempdir().unwrap();
    touch(d.path(), &["file10.txt", "file2.txt", "Đà Lạt.txt", "dz.txt"]);
    fs::create_dir(d.path().join("z")).unwrap();
    let l = open_wait(d.path(), View::default());
    assert_eq!(names(&l), ["z", "dz.txt", "Đà Lạt.txt", "file2.txt", "file10.txt"]);
}

#[test]
fn filter_ignores_vietnamese_marks() {
    let d = tempdir().unwrap();
    touch(d.path(), &["Hợp đồng.pdf", "ảnh.png"]);
    let view = View { filter: "hop dong".into(), ..View::default() };
    assert_eq!(names(&open_wait(d.path(), view)), ["Hợp đồng.pdf"]);
}

#[test]
fn ids_survive_reorder() {
    let d = tempdir().unwrap();
    touch(d.path(), &["a.txt", "b.txt"]);
    let l = open_wait(d.path(), View::default());
    let before = l.page(0, 10);
    let id = before.rows.iter().find(|r| r.name == "a.txt").unwrap().id;
    let version = l.set_view(View { desc: true, ..View::default() });
    assert!(version > before.version);
    assert_eq!(names(&l), ["b.txt", "a.txt"]);
    assert_eq!(l.path_of(id).unwrap().file_name().unwrap(), "a.txt");
}

#[test]
fn sorts_by_size() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("big"), [0u8; 100]).unwrap();
    fs::write(d.path().join("small"), [0u8; 1]).unwrap();
    let l = open_wait(d.path(), View { key: SortKey::Size, desc: true, ..View::default() });
    assert_eq!(names(&l), ["big", "small"]);
}

#[test]
fn invalid_unicode_name_resolves_to_real_file() {
    let d = tempdir().unwrap();
    fs::write(d.path().join(OsString::from_wide(&[0x61, 0xD800])), b"x").unwrap();
    let l = open_wait(d.path(), View::default());
    let id = l.page(0, 10).rows[0].id;
    assert!(l.path_of(id).unwrap().exists());
}

#[test]
fn long_path_is_listed() {
    let d = tempdir().unwrap();
    let mut deep = d.path().to_path_buf();
    for _ in 0..7 {
        deep.push("a".repeat(45));
    }
    fs::create_dir_all(&deep).unwrap();
    touch(&deep, &["f.txt"]);
    assert!(deep.as_os_str().len() > 300);
    assert_eq!(open_wait(&deep, View::default()).page(0, 10).total, 1);
}

#[test]
fn missing_folder_reports_not_found() {
    let d = tempdir().unwrap();
    let (_, last) = open_events(&d.path().join("nope"), View::default());
    assert!(matches!(last, ListEvent::Failed { error } if error.code == ErrorCode::NotFound));
}

#[test]
fn relative_path_is_refused() {
    let (_, last) = open_events(Path::new("crates"), View::default());
    assert!(matches!(last, ListEvent::Failed { error } if error.code == ErrorCode::Invalid));
}

#[test]
fn drive_letter_alone_means_root() {
    let l = open_wait(Path::new("C:"), View::default());
    assert!(names(&l).iter().any(|n| n == "Windows"));
}

#[test]
fn hidden_files_are_skipped_by_default() {
    let d = tempdir().unwrap();
    touch(d.path(), &["visible.txt"]);
    let mut o = fs::OpenOptions::new();
    o.write(true).create(true).attributes(0x2);
    o.open(d.path().join("hidden.txt")).unwrap();
    assert_eq!(names(&open_wait(d.path(), View::default())), ["visible.txt"]);
    let shown = View { show_hidden: true, ..View::default() };
    assert_eq!(names(&open_wait(d.path(), shown)), ["hidden.txt", "visible.txt"]);
}

#[test]
fn page_past_end_is_empty() {
    let d = tempdir().unwrap();
    touch(d.path(), &["a"]);
    assert!(open_wait(d.path(), View::default()).page(999, 50).rows.is_empty());
}

#[test]
fn forward_slashes_are_normalized() {
    let d = tempdir().unwrap();
    touch(d.path(), &["a"]);
    let typed = d.path().to_str().unwrap().replace('\\', "/");
    let l = open_wait(Path::new(&typed), View::default());
    let path = l.path_of(0).unwrap();
    assert!(!path.to_str().unwrap().contains('/'), "{path:?}");
}

#[test]
fn ids_in_returns_inclusive_range_clamped() {
    let d = tempdir().unwrap();
    touch(d.path(), &["a.txt", "b.txt", "c.txt", "d.txt"]);
    let l = open_wait(d.path(), View::default());
    let all: Vec<u32> = l.page(0, 10).rows.into_iter().map(|r| r.id).collect();
    assert_eq!(l.ids_in(0, 3), all);
    assert_eq!(l.ids_in(1, 2), &all[1..=2]);
    assert_eq!(l.ids_in(2, 99), &all[2..]);
    assert!(l.ids_in(3, 1).is_empty());
    assert!(l.ids_in(4, 5).is_empty());

    l.set_view(View { desc: true, ..View::default() });
    let reversed: Vec<u32> = all.iter().copied().rev().collect();
    assert_eq!(l.ids_in(0, 1), &reversed[0..=1]);

    let empty = tempdir().unwrap();
    let e = open_wait(empty.path(), View::default());
    assert!(e.ids_in(0, 0).is_empty());
    assert!(e.ids_in(0, u32::MAX).is_empty());
}

#[test]
fn visible_keeps_input_order_and_drops_hidden() {
    let d = tempdir().unwrap();
    touch(d.path(), &["alpha.txt", "apricot.txt", "doc.txt"]);
    let l = open_wait(d.path(), View::default());
    let rows = l.page(0, 10).rows;
    let id = |name: &str| rows.iter().find(|r| r.name == name).unwrap().id;
    let (alpha, apricot, doc) = (id("alpha.txt"), id("apricot.txt"), id("doc.txt"));

    l.set_view(View { filter: "a".into(), ..View::default() });
    assert_eq!(l.visible(&[apricot, doc, 999, alpha]), vec![apricot, alpha]);
    assert!(l.visible(&[]).is_empty());
}

#[test]
fn names_of_returns_lossy_names_and_skips_unknown() {
    let d = tempdir().unwrap();
    touch(d.path(), &["a.txt", "b.txt"]);
    fs::write(d.path().join(OsString::from_wide(&[0x61, 0xD800])), b"x").unwrap();
    let l = open_wait(d.path(), View::default());
    let rows = l.page(0, 10).rows;
    let a = rows.iter().find(|r| r.name == "a.txt").unwrap().id;
    let b = rows.iter().find(|r| r.name == "b.txt").unwrap().id;
    let bad = rows.iter().find(|r| r.id != a && r.id != b).unwrap().id;

    assert_eq!(l.names_of(&[b, 999, bad, a]), vec!["b.txt", "a\u{FFFD}", "a.txt"]);
}

#[test]
fn groups_keep_their_items_together_and_report_sizes() {
    let d = tempdir().unwrap();
    fs::create_dir(d.path().join("thu-muc")).unwrap();
    for (name, len) in [("b.txt", 3), ("a.md", 0), ("c.md", 20_000), ("1.txt", 1)] {
        fs::write(d.path().join(name), vec![0u8; len]).unwrap();
    }
    let l = open_wait(d.path(), View { group: Some(SortKey::Type), ..View::default() });
    let groups = |l: &Listing| l.page(0, 500).groups.into_iter().map(|g| (g.label, g.count)).collect::<Vec<_>>();
    assert_eq!(names(&l), ["thu-muc", "a.md", "c.md", "1.txt", "b.txt"]);
    assert_eq!(groups(&l), [(String::new(), 1), ("md".into(), 2), ("txt".into(), 2)]);

    l.set_view(View { group: Some(SortKey::Size), ..View::default() });
    assert_eq!(names(&l), ["thu-muc", "a.md", "1.txt", "b.txt", "c.md"]);
    let labels: Vec<String> = groups(&l).into_iter().map(|g| g.0).collect();
    assert_eq!(labels, ["Thư mục", "Trống", "Rất nhỏ", "Nhỏ"]);

    l.set_view(View { group: Some(SortKey::Name), ..View::default() });
    let labels: Vec<String> = groups(&l).into_iter().map(|g| g.0).collect();
    assert_eq!(labels, ["0 – 9", "A", "B", "C", "T"]);

    // Reversing sort on the grouped column reverses the groups as well.
    l.set_view(View { group: Some(SortKey::Name), desc: true, ..View::default() });
    assert_eq!(groups(&l)[0].0, "T");

    l.set_view(View { group: Some(SortKey::Modified), ..View::default() });
    assert_eq!(groups(&l), [("Hôm nay".to_string(), 5)]);
    l.set_view(View::default());
    assert!(groups(&l).is_empty());
}

#[test]
fn finds_by_prefix_from_a_position_and_sums_file_sizes() {
    let d = tempdir().unwrap();
    fs::create_dir(d.path().join("anh")).unwrap();
    for (name, len) in [("Báo cáo.txt", 3), ("bang.txt", 5), ("z.txt", 7)] {
        fs::write(d.path().join(name), vec![0u8; len]).unwrap();
    }
    let l = open_wait(d.path(), View::default());
    assert_eq!(names(&l), ["anh", "bang.txt", "Báo cáo.txt", "z.txt"]);
    // Case- and accent-insensitive; wraps around from the given position.
    assert_eq!(l.find_prefix("BA", 0), Some(1));
    assert_eq!(l.find_prefix("ba", 2), Some(2));
    assert_eq!(l.find_prefix("ba", 3), Some(1));
    assert_eq!(l.find_prefix("x", 0), None);
    assert_eq!(l.size_of(&l.ids_in(1, 3)), Some(15));
    assert_eq!(l.size_of(&l.ids_in(0, 3)), None);
}

#[test]
fn sorts_by_properties_that_are_read_on_demand() {
    let d = tempdir().unwrap();
    touch(d.path(), &["a.jpg", "b.jpg", "c.jpg", "d.jpg"]);
    let listing = open_wait(d.path(), View::default());
    let missing = listing.missing_properties();
    assert_eq!(missing.len(), 4);
    let values = [("a.jpg", "1920 x 1080", "Vy"), ("b.jpg", "640 x 480", "an"), ("c.jpg", "", "Bình"), ("d.jpg", "4000 × 3000", "")];
    listing.add_properties(missing.iter().map(|(name, at, _)| {
        let (_, dimensions, author) = values.iter().find(|v| v.0 == name).unwrap();
        (name.clone(), *at, Properties { dimensions: dimensions.to_string(), author: author.to_string() })
    }));
    assert!(listing.missing_properties().is_empty());
    let view = View { key: SortKey::Dimensions, ..View::default() };
    listing.set_view(view.clone());
    // Sort by pixel count, not lexicographically; missing values come first.
    assert_eq!(names(&listing), ["c.jpg", "b.jpg", "a.jpg", "d.jpg"]);
    listing.set_view(View { desc: true, ..view });
    assert_eq!(names(&listing), ["d.jpg", "a.jpg", "b.jpg", "c.jpg"]);
    listing.set_view(View { key: SortKey::Author, ..View::default() });
    assert_eq!(names(&listing), ["d.jpg", "b.jpg", "c.jpg", "a.jpg"]);
}

/// `open` runs on the UI thread: if a server is down, only the listing should wait, not the app.
#[test]
fn opening_a_dead_share_does_not_hold_the_caller() {
    for path in [r"\\sfe-may-khong-co\chia-se", r"\\sfe-may-khong-co\chia-se\g.zip\trong"] {
        let start = std::time::Instant::now();
        let listing = Listing::open(Path::new(path), View::default(), |_| {});
        let held = start.elapsed();
        listing.cancel();
        assert!(held < Duration::from_millis(200), "{path}: {held:?}");
    }
}
