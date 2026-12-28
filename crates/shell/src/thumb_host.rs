//! Phía app của tiến trình vẽ ảnh thu nhỏ.

use std::io::{BufRead, BufReader, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};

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
    /// Đọc hay ghi thuộc tính sửa được.
    #[serde(default)]
    pub props: Option<PropsAsk>,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum PropsAsk {
    Read,
    Write(Props),
}

/// Thuộc tính người dùng sửa được; chuỗi rỗng là không có.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Props {
    pub title: String,
    /// Các thẻ, cách nhau bằng `;`.
    pub tags: String,
    /// 0 đến 5 sao.
    pub stars: u32,
    pub comment: String,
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
    #[serde(default)]
    pub props: Option<Props>,
    #[serde(default)]
    pub error: Option<SfeError>,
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
        self.ask(path, size, icon_only, false, None)?.png
    }

    pub fn details(&self, path: &Path) -> Option<Details> {
        self.ask(path, 0, false, true, None)?.details
    }

    pub fn props(&self, path: &Path) -> Option<Props> {
        self.ask(path, 0, false, false, Some(PropsAsk::Read))?.props
    }

    pub fn set_props(&self, path: &Path, props: Props) -> Result<(), SfeError> {
        let reply = self.ask(path, 0, false, false, Some(PropsAsk::Write(props)));
        match reply {
            Some(ThumbReply { error: None, .. }) => Ok(()),
            Some(ThumbReply { error: Some(e), .. }) => Err(e),
            None => Err(SfeError::new(ErrorCode::Io, "Không ghi được thuộc tính.")),
        }
    }

    /// Tiến trình vẽ lỗi hay treo thì bỏ, lần sau mở cái mới.
    fn ask(&self, path: &Path, size: i32, icon_only: bool, details: bool, props: Option<PropsAsk>) -> Option<ThumbReply> {
        let request = ThumbRequest { path: path.as_os_str().encode_wide().collect(), size, icon_only, details, props };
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
