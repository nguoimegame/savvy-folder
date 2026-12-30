use std::fs;
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::sync::Arc;
use std::time::Duration;

use sfe_core::listing::{ListEvent, Listing, SortKey, View};

fn open(dir: &std::path::Path, view: View) -> (Arc<Listing>, Receiver<ListEvent>) {
    let (tx, rx) = channel();
    let listing = Listing::watch(dir, view, move |e| drop(tx.send(e)));
    while !matches!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), ListEvent::Done { .. }) {}
    (listing, rx)
}

fn names(listing: &Listing) -> Vec<String> {
    listing.page(0, 100).rows.into_iter().map(|r| r.name).collect()
}

/// Wait until the listing contains exactly these names.
fn wait_for(listing: &Listing, rx: &Receiver<ListEvent>, wanted: &[&str]) {
    while names(listing) != wanted {
        let event = rx.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| panic!("vẫn là {:?}", names(listing)));
        assert!(matches!(event, ListEvent::Changed { .. }), "{event:?}");
    }
}

#[test]
fn outside_changes_show_up_and_ids_stay_with_their_files() {
    let d = tempfile::tempdir().unwrap();
    for name in ["a.txt", "b.txt"] {
        fs::write(d.path().join(name), "").unwrap();
    }
    let (listing, rx) = open(d.path(), View::default());
    let b = listing.ids_of(&["b.txt".into()]);
    fs::write(d.path().join("c.txt"), "").unwrap();
    wait_for(&listing, &rx, &["a.txt", "b.txt", "c.txt"]);
    fs::remove_file(d.path().join("a.txt")).unwrap();
    wait_for(&listing, &rx, &["b.txt", "c.txt"]);
    assert_eq!(listing.ids_of(&["b.txt".into()]), b);
    assert!(listing.ids_of(&["a.txt".into()]).is_empty());
    assert!(listing.visible(&[0, 1, 2]).len() == 2);
    fs::write(d.path().join("a.txt"), "").unwrap();
    wait_for(&listing, &rx, &["a.txt", "b.txt", "c.txt"]);
    listing.cancel();
}

#[test]
fn sorting_by_type_groups_extensions_and_keeps_folders_first() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join("thu muc")).unwrap();
    for name in ["a.txt", "b.jpg", "c.txt", "d"] {
        fs::write(d.path().join(name), "").unwrap();
    }
    let (listing, _rx) = open(d.path(), View { key: SortKey::Type, ..View::default() });
    assert_eq!(names(&listing), ["thu muc", "d", "b.jpg", "a.txt", "c.txt"]);
}

#[test]
fn protected_system_files_need_their_own_switch() {
    let d = tempfile::tempdir().unwrap();
    for (name, flags) in [("an.txt", &["+h"][..]), ("he-thong.txt", &["+h", "+s"]), ("thuong.txt", &[])] {
        let path = d.path().join(name);
        fs::write(&path, "").unwrap();
        if !flags.is_empty() {
            assert!(Command::new("attrib").args(flags).arg(&path).status().unwrap().success());
        }
    }
    let shown = |show_hidden, show_system| names(&open(d.path(), View { show_hidden, show_system, ..View::default() }).0);
    assert_eq!(shown(false, true), ["thuong.txt"]);
    assert_eq!(shown(true, false), ["an.txt", "thuong.txt"]);
    assert_eq!(shown(true, true), ["an.txt", "he-thong.txt", "thuong.txt"]);
}
