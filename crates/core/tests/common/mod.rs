// Mỗi file test chỉ dùng một phần các hàm này.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use sfe_core::access::Caller;
use sfe_core::settings::AiSettings;

pub fn junction(link: &Path, target: &Path) {
    let made = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(target).output().unwrap();
    assert!(made.status.success(), "không tạo được junction");
}

pub fn ai(roots: &[&Path]) -> Caller {
    Caller::Ai(AiSettings { enabled: true, roots: roots.iter().map(|r| PathBuf::from(r)).collect() })
}
