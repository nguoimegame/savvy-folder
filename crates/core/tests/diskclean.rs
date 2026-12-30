//! Disk cleanup: remove only the targeted junk, keeping recent files, links, and files in use.

use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

use sfe_core::clock::now_ms;
use sfe_core::diskclean::{Junk, TEMP_KEEP_MS, Tally, clean, measure};

fn write(root: &Path, rel: &str, bytes: usize) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

/// Timestamp by which everything just created in the test is past the retention period.
fn later() -> i64 {
    now_ms() + TEMP_KEEP_MS + 60_000
}

fn tally(bytes: u64, files: u64, left: u64) -> Tally {
    Tally { bytes, files, left }
}

#[test]
fn measuring_changes_nothing_and_matches_what_cleaning_removes() {
    let local = tempfile::tempdir().unwrap();
    let root = local.path();
    write(root, r"Temp\a.tmp", 10);
    write(root, r"Temp\sau\hon\b.tmp", 20);
    assert_eq!(measure(root, Junk::Temp, later()), tally(30, 2, 0));
    assert!(root.join(r"Temp\sau\hon\b.tmp").exists());
    assert_eq!(clean(root, Junk::Temp, later()), tally(30, 2, 0));
    // The Temp folder itself must remain, with its contents cleared.
    assert_eq!(fs::read_dir(root.join("Temp")).unwrap().count(), 0);
}

#[test]
fn recent_temp_files_stay_even_when_their_modified_date_is_old() {
    let local = tempfile::tempdir().unwrap();
    let root = local.path();
    write(root, r"Temp\vua giai nen.txt", 10);
    let file = fs::File::options().write(true).open(root.join(r"Temp\vua giai nen.txt")).unwrap();
    file.set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000_000)).unwrap();
    drop(file);
    fs::create_dir(root.join(r"Temp\moi")).unwrap();
    assert_eq!(clean(root, Junk::Temp, now_ms()), tally(0, 0, 0));
    assert!(root.join(r"Temp\vua giai nen.txt").exists());
    assert!(root.join(r"Temp\moi").exists());

    // Keep recently modified files even if they were created long ago.
    let file = fs::File::options().write(true).open(root.join(r"Temp\vua giai nen.txt")).unwrap();
    file.set_modified(UNIX_EPOCH + Duration::from_millis(later() as u64)).unwrap();
    drop(file);
    assert_eq!(clean(root, Junk::Temp, later()), tally(0, 0, 0));
}

#[test]
fn neighbours_of_the_junk_are_never_touched() {
    let local = tempfile::tempdir().unwrap();
    let root = local.path();
    let keep = [
        r"Microsoft\Windows\Explorer\iconcache_16.db",
        r"Microsoft\Windows\Explorer\khac\thumbcache_1.db",
        r"Microsoft\Windows\INetCache\Content.Outlook\dang mo.docx",
        r"Microsoft\Windows\WinX\a.lnk",
        r"App\du lieu.db",
    ];
    for rel in keep {
        write(root, rel, 1);
    }
    write(root, r"Microsoft\Windows\Explorer\ThumbCache_256.db", 5);
    write(root, r"Microsoft\Windows\INetCache\IE\x\a.js", 6);
    write(root, r"D3DSCache\k\a.bin", 7);
    write(root, r"Microsoft\Windows\WER\ReportQueue\r\a.wer", 8);
    write(root, r"CrashDumps\app.dmp", 9);
    let removed: u64 = Junk::ALL.into_iter().map(|junk| clean(root, junk, now_ms()).bytes).sum();
    assert_eq!(removed, 5 + 6 + 7 + 8 + 9);
    for rel in keep {
        assert!(root.join(rel).exists(), "{rel}");
    }
}

#[test]
fn links_are_not_followed() {
    let local = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    write(outside.path(), "quan trong.txt", 10);
    let root = local.path();
    fs::create_dir(root.join("Temp")).unwrap();
    let junction = |at: &Path| {
        let made = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(outside.path()).output().unwrap();
        assert!(made.status.success());
    };
    // Both links inside the temp folder and a junk folder that is itself a link.
    junction(&root.join(r"Temp\lien ket"));
    junction(&root.join("CrashDumps"));
    assert_eq!(clean(root, Junk::Temp, later()), tally(0, 0, 0));
    assert_eq!(clean(root, Junk::Reports, later()), tally(0, 0, 0));
    assert!(outside.path().join("quan trong.txt").exists());
    fs::remove_dir(root.join(r"Temp\lien ket")).unwrap();
    fs::remove_dir(root.join("CrashDumps")).unwrap();
}

#[test]
fn files_in_use_are_left_and_counted() {
    let local = tempfile::tempdir().unwrap();
    let root = local.path();
    write(root, r"Temp\app\dang dung.tmp", 10);
    write(root, r"Temp\app\xong.tmp", 20);
    let held = fs::File::options().read(true).share_mode(0).open(root.join(r"Temp\app\dang dung.tmp")).unwrap();
    assert_eq!(clean(root, Junk::Temp, later()), tally(20, 1, 1));
    drop(held);
    assert!(root.join(r"Temp\app\dang dung.tmp").exists());
}

#[test]
fn missing_folders_are_empty() {
    let local = tempfile::tempdir().unwrap();
    for junk in Junk::ALL {
        assert_eq!(measure(local.path(), junk, later()), Tally::default());
    }
}

#[test]
fn only_rebuildable_browser_caches_go_in_every_profile() {
    let local = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = local.path();
    let keep = [
        r"Google\Chrome\User Data\Default\Network\Cookies",
        r"Google\Chrome\User Data\Default\Login Data",
        r"Google\Chrome\User Data\Default\History",
        r"Google\Chrome\User Data\Default\Service Worker\CacheStorage\a",
        r"Google\Chrome\User Data\Local State",
        r"Microsoft\Edge\User Data\Profile 1\Login Data",
        r"Mozilla\Firefox\Profiles\a.default\startupCache\a",
    ];
    for rel in keep {
        write(root, rel, 1);
    }
    write(root, r"Google\Chrome\User Data\Default\Cache\Cache_Data\f_1", 10);
    write(root, r"Google\Chrome\User Data\Profile 2\Code Cache\js\a", 20);
    write(root, r"Google\Chrome\User Data\ShaderCache\data_1", 30);
    write(root, r"Microsoft\Edge\User Data\Default\GPUCache\data_1", 5);
    write(root, r"Mozilla\Firefox\Profiles\a.default\cache2\entries\A", 7);
    // A profile that is a link belongs to somewhere else.
    write(outside.path(), r"Cache\quan trong", 9);
    let link = root.join(r"Google\Chrome\User Data\Lien ket");
    assert!(Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(outside.path()).output().unwrap().status.success());

    assert_eq!(measure(root, Junk::Chrome, now_ms()), tally(60, 3, 0));
    assert_eq!(clean(root, Junk::Chrome, now_ms()), tally(60, 3, 0));
    assert!(root.join(r"Microsoft\Edge\User Data\Default\GPUCache\data_1").exists());
    assert_eq!(clean(root, Junk::Edge, now_ms()), tally(5, 1, 0));
    assert_eq!(clean(root, Junk::Firefox, now_ms()), tally(7, 1, 0));
    for rel in keep {
        assert!(root.join(rel).exists(), "{rel}");
    }
    assert!(outside.path().join(r"Cache\quan trong").exists());
    fs::remove_dir(link).unwrap();
}
