use std::ffi::OsStr;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Một chương trình dòng lệnh chạy ngầm: không hiện cửa sổ console, không chờ người dùng gõ.
pub fn background(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null());
    command
}
