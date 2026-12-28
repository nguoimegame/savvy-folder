//! Phía app của tiến trình vẽ ảnh thu nhỏ.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sfe_core::attributes::is_cloud_only_at;
use sfe_core::error::{ErrorCode, SfeError};

use crate::pool::Pool;
use crate::{one_shot, wide};

/// Trình vẽ lâu hơn chừng này thì coi là treo.
const PATIENCE: Duration = Duration::from_secs(10);
/// Số tiến trình vẽ cùng lúc, trên máy đủ nhân. Hơn nữa thì nhanh thêm không đáng với RAM.
const AT_ONCE: usize = 4;
pub const THUMBS: &str = "--thumbs";

#[derive(Serialize, Deserialize)]
pub struct ThumbRequest {
    /// Mã UTF-16, để tên lạ không bị hỏng.
    pub path: Vec<u16>,
    pub ask: ThumbAsk,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum ThumbAsk {
    Image { size: i32, icon_only: bool },
    Details,
    ReadProps,
    WriteProps(Props),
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

/// Trả lời cho loại yêu cầu cùng tên. `None` khi Windows không làm được.
#[derive(Serialize, Deserialize)]
pub enum ThumbReply {
    /// Ảnh PNG dạng `data:`.
    Image(Option<String>),
    Details(Option<Details>),
    Props(Option<Props>),
    Written(Result<(), SfeError>),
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

/// Vẽ ảnh và đọc thuộc tính. Cả hai đều phải đọc nội dung file, nên file chỉ có trên mây thì không
/// làm: Windows sẽ tải nó về.
pub struct ThumbHost {
    exe: PathBuf,
    procs: Pool<Proc>,
    at_once: usize,
}

impl ThumbHost {
    pub fn new(exe: PathBuf) -> Self {
        let at_once = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, AT_ONCE);
        Self { exe, procs: Pool::new(at_once), at_once }
    }

    /// Số việc làm được cùng lúc; xin nhiều hơn thì phải chờ.
    pub fn at_once(&self) -> usize {
        self.at_once
    }

    /// `None` khi không vẽ được. File chỉ có trên mây thì chỉ có icon.
    pub fn image(&self, path: &Path, size: i32, icon_only: bool) -> Option<String> {
        let icon_only = icon_only || is_cloud_only_at(path);
        match self.ask(path, ThumbAsk::Image { size, icon_only })? {
            ThumbReply::Image(png) => png,
            _ => None,
        }
    }

    pub fn details(&self, path: &Path) -> Option<Details> {
        match self.read(path, ThumbAsk::Details)? {
            ThumbReply::Details(details) => details,
            _ => None,
        }
    }

    pub fn props(&self, path: &Path) -> Option<Props> {
        match self.read(path, ThumbAsk::ReadProps)? {
            ThumbReply::Props(props) => props,
            _ => None,
        }
    }

    pub fn set_props(&self, path: &Path, props: Props) -> Result<(), SfeError> {
        match self.ask(path, ThumbAsk::WriteProps(props)) {
            Some(ThumbReply::Written(result)) => result,
            _ => Err(SfeError::new(ErrorCode::Io, "Không ghi được thuộc tính.")),
        }
    }

    fn read(&self, path: &Path, ask: ThumbAsk) -> Option<ThumbReply> {
        if is_cloud_only_at(path) { None } else { self.ask(path, ask) }
    }

    /// Tiến trình vẽ lỗi hay treo thì bỏ, lần sau mở cái mới.
    fn ask(&self, path: &Path, ask: ThumbAsk) -> Option<ThumbReply> {
        let line = serde_json::to_string(&ThumbRequest { path: wide::encode(path), ask }).ok()?;
        let answer = self.procs.with(
            || self.spawn(),
            |proc| {
                writeln!(proc.stdin, "{line}").and_then(|()| proc.stdin.flush()).ok()?;
                proc.replies.recv_timeout(PATIENCE).ok()
            },
        )?;
        serde_json::from_str(&answer).ok()
    }

    fn spawn(&self) -> Option<Proc> {
        let mut child = one_shot::spawn(&self.exe, THUMBS, Stdio::inherit()).ok()?;
        let stdin = child.stdin.take()?;
        let replies = one_shot::lines(child.stdout.take()?);
        Some(Proc { child, stdin, replies })
    }
}
