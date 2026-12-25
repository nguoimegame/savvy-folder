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
    // Mọi file đều có Copy và Properties, dù Windows đặt ngôn ngữ nào thì menu cũng nhiều mục.
    assert!(all.len() >= 5, "{all:?}");
}

/// Windows nạp extension kiểu mới (WinRAR, VS Code...) ở nền, nên menu đầu tiên từng bị thiếu mục.
/// Máy không cài extension kiểu đó thì test này luôn đạt. Không đòi hai menu giống hệt nhau:
/// khi máy bận, Windows đôi lúc hiện hai lần một mục có cả kiểu cũ và mới (Notepad++).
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

/// Chỉ chạy khi đặt SFE_EXPECT_MENU, ví dụ TortoiseGit.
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
    // `sort.exe` chờ hết stdin mới in gì đó, nên giống một host đang treo.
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
    // File .cmd tự ghi dấu, để biết Windows đã chạy nó thật.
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

/// Windows gọi menu theo một thư mục: mục của thư mục khác sẽ thành file trùng tên trong thư mục đầu.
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

/// Cần `CMF_CANRENAME`. Windows ngôn ngữ khác thì tên mục khác, nên bỏ qua.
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
