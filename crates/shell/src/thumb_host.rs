//! App side of the thumbnail rendering process.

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

/// A renderer taking longer than this is considered hung.
const PATIENCE: Duration = Duration::from_secs(10);
/// Concurrent renderer processes on machines with enough cores. More adds RAM cost for little gain.
const AT_ONCE: usize = 4;
pub const THUMBS: &str = "--thumbs";

#[derive(Serialize, Deserialize)]
pub struct ThumbRequest {
    /// UTF-16 code units so unusual filenames are not corrupted.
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

/// User-editable properties; empty string means unset.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Props {
    pub title: String,
    /// Tags separated by `;`.
    pub tags: String,
    /// 0 to 5 stars.
    pub stars: u32,
    pub comment: String,
}

/// Properties Windows reads from inside the file; empty string means absent.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Details {
    pub dimensions: String,
    pub author: String,
}

/// Reply for the matching request type. `None` when Windows cannot produce it.
#[derive(Serialize, Deserialize)]
pub enum ThumbReply {
    /// PNG image as a `data:` URL.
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

/// Renders thumbnails and reads properties. Both must read file contents, so online-only cloud
/// files are skipped so Windows does not download them.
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

    /// Max concurrent jobs; requesting more waits for a free slot.
    pub fn at_once(&self) -> usize {
        self.at_once
    }

    /// `None` when it cannot be rendered. Online-only cloud files only get an icon.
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

    /// If a renderer fails or hangs, drop it and spawn a new one next time.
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
