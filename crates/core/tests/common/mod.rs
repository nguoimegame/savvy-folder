// Each test file only uses a subset of these helpers.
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

/// Deny folder listing for everyone; restore on drop so the temp folder can be deleted.
pub struct Denied(PathBuf);

impl Denied {
    pub fn new(dir: PathBuf) -> Self {
        icacls(&dir, &["/deny", "*S-1-1-0:(RD)"]);
        Self(dir)
    }
}

impl Drop for Denied {
    fn drop(&mut self) {
        icacls(&self.0, &["/remove:d", "*S-1-1-0"]);
    }
}

fn icacls(dir: &Path, args: &[&str]) {
    let done = std::process::Command::new("icacls").arg(dir).args(args).output().unwrap();
    assert!(done.status.success(), "icacls lỗi: {done:?}");
}
