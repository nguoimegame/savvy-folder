//! Phía app của `sfe-shell-host --op`.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::{FileOp, Report};

use crate::{allow_foreground, one_shot};

pub const OPS: &str = "--op";

/// Một lệnh thao tác file.
#[derive(Debug, Serialize, Deserialize)]
pub struct OpRequest {
    pub ops: Vec<FileOp>,
    /// Cửa sổ làm chủ các hộp thoại; 0 là không có.
    pub owner: isize,
    /// Không bao giờ xóa vĩnh viễn: mục không vào Thùng rác được thì bỏ.
    pub recycle_only: bool,
    /// Không hiện hộp thoại nào. Chỉ test dùng.
    pub silent: bool,
}

/// Chạy lệnh trong một tiến trình riêng, để chép lâu không chặn menu và extension lỗi không kéo app
/// theo. Không tự thử lại: lệnh có thể đã chạy một phần.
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
