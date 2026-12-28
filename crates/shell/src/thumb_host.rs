//! Phía app của tiến trình vẽ ảnh thu nhỏ.

use std::io::{BufRead, BufReader, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Trình vẽ lâu hơn chừng này thì coi là treo.
const PATIENCE: Duration = Duration::from_secs(10);
pub const THUMBS: &str = "--thumbs";

#[derive(Serialize, Deserialize)]
pub struct ThumbRequest {
    /// Mã UTF-16, để tên lạ không bị hỏng.
    pub path: Vec<u16>,
    pub size: i32,
    pub icon_only: bool,
    /// Đọc thuộc tính thay vì vẽ ảnh.
    pub details: bool,
}

/// Thuộc tính Windows đọc được từ trong file; chuỗi rỗng là không có.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Details {
    pub dimensions: String,
    pub author: String,
}

#[derive(Serialize, Deserialize)]
pub struct ThumbReply {
    /// Ảnh PNG dạng `data:`; `None` khi Windows không vẽ được.
    pub png: Option<String>,
    pub details: Option<Details>,
}

struct Proc {
    child: Child,
    stdin: ChildStdin,
    replies: Receiver<String>,
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct ThumbHost {
    exe: PathBuf,
    proc: Mutex<Option<Proc>>,
}

impl ThumbHost {
    pub fn new(exe: PathBuf) -> Self {
        Self { exe, proc: Mutex::new(None) }
    }

    /// `None` khi không vẽ được.
    pub fn image(&self, path: &Path, size: i32, icon_only: bool) -> Option<String> {
        self.ask(path, size, icon_only, false)?.png
    }

    pub fn details(&self, path: &Path) -> Option<Details> {
        self.ask(path, 0, false, true)?.details
    }

    /// Tiến trình vẽ lỗi hay treo thì bỏ, lần sau mở cái mới.
    fn ask(&self, path: &Path, size: i32, icon_only: bool, details: bool) -> Option<ThumbReply> {
        let request = ThumbRequest { path: path.as_os_str().encode_wide().collect(), size, icon_only, details };
        let line = serde_json::to_string(&request).ok()?;
        let mut slot = self.proc.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if slot.is_none() {
            *slot = self.spawn();
        }
        let proc = slot.as_mut()?;
        let answer = writeln!(proc.stdin, "{line}")
            .and_then(|()| proc.stdin.flush())
            .ok()
            .and_then(|()| proc.replies.recv_timeout(PATIENCE).ok());
        match answer {
            Some(answer) => serde_json::from_str::<ThumbReply>(&answer).ok(),
            None => {
                *slot = None;
                None
            }
        }
    }

    fn spawn(&self) -> Option<Proc> {
        let mut child = Command::new(&self.exe).arg(THUMBS).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().ok()?;
        let stdin = child.stdin.take()?;
        let stdout = BufReader::new(child.stdout.take()?);
        let (tx, replies) = channel();
        std::thread::spawn(move || {
            for line in stdout.lines() {
                let Ok(line) = line else { return };
                if tx.send(line).is_err() {
                    return;
                }
            }
        });
        Some(Proc { child, stdin, replies })
    }
}
