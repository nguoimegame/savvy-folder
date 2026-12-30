//! App side of `sfe-shell-host --op`.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::{FileOp, Report};

use crate::{allow_foreground, one_shot};

pub const OPS: &str = "--op";

/// A file operation command.
#[derive(Debug, Serialize, Deserialize)]
pub struct OpRequest {
    pub ops: Vec<FileOp>,
    /// Window owning the dialogs; 0 means none.
    pub owner: isize,
    /// Never delete permanently: skip items that cannot be moved to the Recycle Bin.
    pub recycle_only: bool,
    /// Show no dialogs at all. Tests only.
    pub silent: bool,
}

/// Runs the command in a separate process so long copies do not block menus and a buggy extension
/// cannot take the app down. Does not auto-retry: the command may have partially run.
pub fn run_op(exe: &Path, request: &OpRequest) -> Result<Report, SfeError> {
    let failed = |what: String| SfeError::new(ErrorCode::Io, format!("Thao tác file gặp lỗi: {what}"));
    let mut child = one_shot::spawn(exe, OPS, Stdio::inherit()).map_err(|e| failed(e.to_string()))?;
    allow_foreground(&child);
    let mut answer = String::new();
    let talked = one_shot::send(&mut child, request).and_then(|()| {
        let stdout = child.stdout.take().ok_or_else(|| std::io::Error::other("thiếu stdout"))?;
        BufReader::new(stdout).read_line(&mut answer)
    });
    let _ = child.wait();
    match talked {
        Ok(read) if read > 0 => serde_json::from_str(&answer).map_err(|e| failed(e.to_string())),
        _ => Err(failed("tiến trình phụ đã dừng".into())),
    }
}
