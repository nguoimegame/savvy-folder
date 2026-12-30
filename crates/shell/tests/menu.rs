use std::fs;
use std::path::PathBuf;

use sfe_core::error::ErrorCode;
use sfe_core::path::MIXED_FOLDERS;
use sfe_shell::{MenuItem, ShellHost};
use tempfile::tempdir;

fn host() -> ShellHost {
    ShellHost::new(PathBuf::from(env!("CARGO_BIN_EXE_sfe-shell-host")))
}

fn titles(items: &[MenuItem]) -> Vec<String> {
    items.iter().flat_map(|i| std::iter::once(i.title.clone()).chain(titles(&i.children))).collect()
}

#[test]
fn lists_standard_commands() {
    let d = tempdir().unwrap();
    let file = d.path().join("ghi chú.txt");
    fs::write(&file, b"x").unwrap();
    let items = host().list(&[file]).unwrap();
    let all = titles(&items);
    // Every file has Copy and Properties, so regardless of Windows language the menu has many items.
    assert!(all.len() >= 5, "{all:?}");
}

/// Windows loads modern shell extensions (WinRAR, VS Code, etc.) in the background, so the first
/// menu used to miss items. On machines without such extensions this test always passes. Do not
/// require the two menus to be identical: under load, Windows occasionally duplicates an item that
/// registers both old and new handlers (Notepad++).
#[test]
fn first_menu_is_as_complete_as_later_ones() {
    let d = tempdir().unwrap();
    let file = d.path().join("a.txt");
    fs::write(&file, b"x").unwrap();
    let host = host();
    let top = || host.list(std::slice::from_ref(&file)).unwrap().into_iter().map(|i| i.title).collect::<Vec<_>>();
    let first = top();
    std::thread::sleep(std::time::Duration::from_secs(3));
    let missing: Vec<_> = top().into_iter().filter(|title| !first.contains(title)).collect();
    assert!(missing.is_empty(), "menu đầu thiếu {missing:?}");
}

/// Only runs when SFE_EXPECT_MENU is set, e.g. TortoiseGit.
#[test]
fn lists_third_party_commands() {
    let Ok(expected) = std::env::var("SFE_EXPECT_MENU") else {
        eprintln!("bỏ qua: chưa đặt SFE_EXPECT_MENU");
        return;
    };
    let d = tempdir().unwrap();
    let all = titles(&host().list(&[d.path().to_path_buf()]).unwrap());
    println!("{all:?}");
    assert!(all.iter().any(|t| t.contains(&expected)), "{all:?}");
}

#[test]
fn recovers_after_host_dies() {
    let d = tempdir().unwrap();
    let file = d.path().join("a.txt");
    fs::write(&file, b"x").unwrap();
    let host = host();
    host.list(std::slice::from_ref(&file)).unwrap();
    host.kill_for_test();
    assert!(host.list(&[file]).is_ok());
}

#[test]
fn missing_file_is_not_found() {
    let d = tempdir().unwrap();
    let err = host().list(&[d.path().join("không có")]).unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
}

#[test]
fn a_stuck_host_reports_busy_instead_of_queueing() {
    // `sort.exe` waits for EOF on stdin before printing anything, mimicking a hung host.
    let host = std::sync::Arc::new(ShellHost::new(PathBuf::from(r"C:\Windows\System32\sort.exe")));
    let first = host.clone();
    std::thread::spawn(move || first.list(&[PathBuf::from(r"C:\Windows")]));
    std::thread::sleep(std::time::Duration::from_millis(300));
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(host.list(&[PathBuf::from(r"C:\Windows")])));
    let second = rx.recv_timeout(std::time::Duration::from_secs(8)).expect("lời gọi thứ hai bị treo theo");
    let error = second.unwrap_err();
    assert!(error.message.contains("đang bận"), "{}", error.message);
}

#[test]
fn opens_a_file_with_its_default_program() {
    let d = tempdir().unwrap();
    // The .cmd file writes a marker so we know Windows actually ran it.
    let script = d.path().join("open-me.cmd");
    fs::write(&script, "@echo ok> \"%~dp0ran.txt\"\r\n").unwrap();
    let host = host();
    host.open(&script).unwrap();
    let marker = d.path().join("ran.txt");
    for _ in 0..100 {
        if marker.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(marker.exists());
    assert_eq!(host.open(&d.path().join("không có.txt")).unwrap_err().code, ErrorCode::NotFound);
}

/// Windows queries menus by a single folder: items from another folder would become same-named
/// files in the first folder.
#[test]
fn rejects_items_from_different_folders() {
    let d = tempdir().unwrap();
    let files = ["a", "b"].map(|dir| {
        fs::create_dir(d.path().join(dir)).unwrap();
        let file = d.path().join(dir).join("x.txt");
        fs::write(&file, dir).unwrap();
        file
    });
    let error = host().list(&files).unwrap_err();
    assert_eq!((error.code, error.message.as_str()), (ErrorCode::Unsupported, MIXED_FOLDERS));

    let other = d.path().join("a").join("y.txt");
    fs::write(&other, "y").unwrap();
    assert!(!host().list(&[files[0].clone(), other]).unwrap().is_empty());
}

/// Requires `CMF_CANRENAME`. Other Windows languages use different item labels, so skip.
#[test]
fn menu_offers_rename() {
    let d = tempdir().unwrap();
    let file = d.path().join("a.txt");
    fs::write(&file, b"x").unwrap();
    let all = titles(&host().list(&[file]).unwrap());
    if !all.iter().any(|t| t == "Delete" || t == "Xóa") {
        eprintln!("bỏ qua: Windows dùng ngôn ngữ khác");
        return;
    }
    assert!(all.iter().any(|t| t == "Rename" || t == "Đổi tên"), "{all:?}");
}

fn text_file(dir: &tempfile::TempDir) -> PathBuf {
    let file = dir.path().join("a.txt");
    fs::write(&file, b"x").unwrap();
    file
}

#[test]
fn loads_only_commands_the_app_lacks() {
    let d = tempdir().unwrap();
    let file = text_file(&d);
    let host = host();
    let all = host.list(std::slice::from_ref(&file)).unwrap();
    let loaded = host.load(&[file]).unwrap().items;
    assert!(!loaded.is_empty());
    assert!(loaded.len() < all.len());
    for own in ["Open", "Cut", "Copy", "Delete", "Rename", "Properties"] {
        assert!(loaded.iter().all(|i| i.title != own), "còn {own}: {loaded:?}");
    }
    assert!(loaded.iter().all(|i| i.separator || i.id != 0 || !i.children.is_empty()), "{loaded:?}");
    let icons: Vec<_> = loaded.iter().filter_map(|i| i.icon.as_deref()).collect();
    assert!(icons.iter().all(|i| i.starts_with("data:image/png;base64,")));
}

/// Other Windows languages use different item labels, so skip.
#[test]
fn runs_a_loaded_command() {
    let d = tempdir().unwrap();
    let file = text_file(&d);
    let host = host();
    let menu = host.load(&[file]).unwrap();
    let Some(link) = menu.items.iter().find(|i| i.title == "Create shortcut" || i.title == "Tạo lối tắt") else {
        eprintln!("bỏ qua: không thấy lệnh tạo lối tắt");
        return;
    };
    assert_eq!(host.invoke(menu.token, link.id).unwrap(), sfe_shell::MenuOutcome::Invoked);
    let made = || fs::read_dir(d.path()).unwrap().any(|e| e.unwrap().path().extension().is_some_and(|x| x == "lnk"));
    for _ in 0..50 {
        if made() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(made());
    // Once run, that menu can no longer be used.
    assert_eq!(host.invoke(menu.token, link.id).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn refuses_a_released_or_replaced_menu() {
    let d = tempdir().unwrap();
    let file = text_file(&d);
    let host = host();
    let first = host.load(std::slice::from_ref(&file)).unwrap();
    let second = host.load(&[file]).unwrap();
    assert_eq!(host.invoke(first.token, 1).unwrap_err().code, ErrorCode::NotFound);
    // Releasing the old menu does not touch the new one; releasing the new one invalidates it.
    host.release(first.token).unwrap();
    host.release(second.token).unwrap();
    assert_eq!(host.invoke(second.token, 1).unwrap_err().code, ErrorCode::NotFound);
}

/// Rapid consecutive right-clicks only load the menu for the last location.
#[test]
fn skips_loads_nobody_waits_for() {
    let d = tempdir().unwrap();
    let file = text_file(&d);
    let host = std::sync::Arc::new(host());
    let calls: Vec<_> = (0..4)
        .map(|_| {
            let (host, file) = (host.clone(), file.clone());
            let call = std::thread::spawn(move || host.load(&[file]).map(|m| m.token));
            std::thread::sleep(std::time::Duration::from_millis(20));
            call
        })
        .collect();
    let answers: Vec<_> = calls.into_iter().map(|c| c.join().unwrap()).collect();
    assert_eq!(answers[3].as_ref().unwrap(), &4);
    assert!(answers[1].is_err() && answers[2].is_err(), "{answers:?}");
}

#[test]
fn properties_of_a_missing_file_is_not_found() {
    let d = tempdir().unwrap();
    let missing = d.path().join("không có");
    assert_eq!(host().properties(std::slice::from_ref(&missing)).unwrap_err().code, ErrorCode::NotFound);
    assert_eq!(host().properties(&[missing.clone(), missing]).unwrap_err().code, ErrorCode::NotFound);
}

/// The menu host takes a full second on app startup; opening files must not wait on it.
#[test]
fn opening_does_not_wait_for_the_menu() {
    let d = tempdir().unwrap();
    let file = text_file(&d);
    let host = std::sync::Arc::new(host());
    let loading = std::thread::spawn({
        let (host, file) = (host.clone(), file.clone());
        move || (host.load(&[file]).is_ok(), std::time::Instant::now())
    });
    std::thread::sleep(std::time::Duration::from_millis(50));
    // A missing item still has to travel all the way to the host without opening any program.
    assert_eq!(host.open(&d.path().join("không có")).unwrap_err().code, ErrorCode::NotFound);
    let answered = std::time::Instant::now();
    let (loaded, at) = loading.join().unwrap();
    assert!(loaded && answered < at);
}
