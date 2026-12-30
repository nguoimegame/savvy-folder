use std::fs::{self, File, FileTimes};
use std::os::windows::fs::FileTimesExt;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use sfe_core::roundup::{Kind, look, unchanged};
use tempfile::tempdir;

const DAY: i64 = 86_400_000;
const NOW: i64 = 1_800_000_000_000;

/// Downloaded file last modified and accessed this many days before `NOW`.
fn put(dir: &Path, name: &str, text: &str, days: i64) {
    fs::write(dir.join(name), text).unwrap();
    age(dir, name, days, days);
}

fn age(dir: &Path, name: &str, days: i64, opened: i64) {
    let at = |days: i64| UNIX_EPOCH + Duration::from_millis((NOW - days * DAY) as u64);
    let times = FileTimes::new().set_created(at(days)).set_modified(at(days)).set_accessed(at(opened));
    File::options().write(true).open(dir.join(name)).unwrap().set_times(times).unwrap();
}

fn seen(dir: &Path, programs: &[&str]) -> Vec<(String, Kind, Option<String>)> {
    let programs: Vec<String> = programs.iter().map(|p| p.to_string()).collect();
    look(dir, NOW, &programs).unwrap().into_iter().map(|i| (i.name, i.kind, i.kept)).collect()
}

#[test]
fn each_file_is_listed_once_with_its_first_reason() {
    let d = tempdir().unwrap();
    let dir = d.path();
    put(dir, "ChromeSetup.exe", "chrome", 10);
    put(dir, "khac.msi", "khác", 40);
    put(dir, "moi.msi", "mới", 10);
    put(dir, "a.pdf", "giống nhau", 5);
    put(dir, "a (1).pdf", "giống nhau", 9);
    put(dir, "bao cao.docx", "một", 30);
    put(dir, "bao cao v2.docx", "hai!", 20);
    put(dir, "cu.zip", "zip cũ rồi", 200);
    put(dir, "moi.zip", "zip", 20);
    fs::create_dir(dir.join("con")).unwrap();
    let kept = |name: &str| Some(name.to_string());
    assert_eq!(seen(dir, &["Google Chrome"]), [
        ("ChromeSetup.exe".into(), Kind::Installer, None),
        ("khac.msi".into(), Kind::Installer, None),
        ("a (1).pdf".into(), Kind::Duplicate, kept("a.pdf")),
        ("bao cao.docx".into(), Kind::OldVersion, kept("bao cao v2.docx")),
        ("cu.zip".into(), Kind::Unused, None),
    ]);
}

#[test]
fn a_program_installer_that_was_just_downloaded_is_left_alone() {
    let d = tempdir().unwrap();
    put(d.path(), "ChromeSetup.exe", "bản mới", 2);
    assert!(seen(d.path(), &["Google Chrome"]).is_empty());
}

#[test]
fn deleting_everything_listed_still_leaves_one_copy_of_each() {
    let d = tempdir().unwrap();
    // All are very old: the kept copy must not also be flagged as unused.
    put(d.path(), "a.pdf", "x", 400);
    put(d.path(), "a (1).pdf", "x", 400);
    put(d.path(), "b.txt", "một", 400);
    put(d.path(), "b final.txt", "hai!", 300);
    let names: Vec<String> = seen(d.path(), &[]).into_iter().map(|i| i.0).collect();
    assert_eq!(names, ["a (1).pdf", "b.txt"]);
}

#[test]
fn a_file_opened_lately_is_in_use_however_old_it_is() {
    let d = tempdir().unwrap();
    put(d.path(), "sach.epub", "x", 900);
    age(d.path(), "sach.epub", 900, 3);
    assert!(seen(d.path(), &[]).is_empty());
}

#[test]
fn a_file_is_only_removable_while_it_and_its_keeper_stay_the_same() {
    let d = tempdir().unwrap();
    let dir = d.path();
    let one = || {
        put(dir, "a.pdf", "giống", 5);
        put(dir, "a (1).pdf", "giống", 5);
        look(dir, NOW, &[]).unwrap().remove(0)
    };
    let item = one();
    assert!(unchanged(dir, &item));
    fs::write(dir.join("a.pdf"), "đã sửa").unwrap();
    assert!(!unchanged(dir, &item));
    let item = one();
    fs::write(dir.join("a (1).pdf"), "đã sửa").unwrap();
    assert!(!unchanged(dir, &item));
    let item = one();
    fs::remove_file(dir.join("a.pdf")).unwrap();
    assert!(!unchanged(dir, &item));
}

#[test]
fn a_program_that_runs_without_installing_is_not_an_installer() {
    let d = tempdir().unwrap();
    for name in ["rufus-4.5.exe", "chrome.exe", "unins000.exe", "uninstall.exe"] {
        put(d.path(), name, name, 60);
    }
    assert!(seen(d.path(), &["Google Chrome"]).is_empty());
    put(d.path(), "python-3.12.1-amd64.exe", "py", 60);
    put(d.path(), "npp.8.6.Installer.exe", "npp", 60);
    let names: Vec<String> = seen(d.path(), &["Python 3.12.1 (64-bit)"]).into_iter().map(|i| i.0).collect();
    assert_eq!(names, ["npp.8.6.Installer.exe", "python-3.12.1-amd64.exe"]);
}

#[test]
fn the_copy_kept_for_a_duplicate_is_never_listed_as_an_old_version() {
    let d = tempdir().unwrap();
    // `a v2` is newest but identical to `a`; keeping `a` must not flag `a` as an older version of
    // `a v1`.
    put(d.path(), "a.pdf", "mới nhất", 30);
    put(d.path(), "a v1.pdf", "cũ", 20);
    put(d.path(), "a v2.pdf", "mới nhất", 10);
    let names: Vec<String> = seen(d.path(), &[]).into_iter().map(|i| i.0).collect();
    assert_eq!(names, ["a v2.pdf"]);
}
