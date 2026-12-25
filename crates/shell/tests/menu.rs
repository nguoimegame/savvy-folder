use std::fs;
use std::path::PathBuf;

use sfe_core::error::ErrorCode;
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
