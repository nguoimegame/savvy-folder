//! Phía app của `sfe-shell-host --images`.

use std::io::{BufRead, BufReader, Write};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};

pub const IMAGES: &str = "--images";

#[derive(Serialize, Deserialize)]
pub struct ImageJob {
    /// Mã UTF-16 của từng ảnh.
    pub sources: Vec<Vec<u16>>,
    /// `jpg`, `png` hoặc `bmp`.
    pub format: String,
    /// Cạnh dài tối đa; 0 là giữ cỡ.
    pub max_side: u32,
}

#[derive(Serialize, Deserialize)]
pub struct ImageDone {
    /// `None`: không đọc hay không ghi được ảnh này.
    pub made: Option<Vec<u16>>,
}

/// File mới đã tạo và số ảnh không làm được.
pub fn convert_images(exe: &Path, job: &ImageJob) -> Result<(Vec<PathBuf>, usize), SfeError> {
    let io = |e: std::io::Error| SfeError::from_io(&e);
    let mut child = Command::new(exe).arg(IMAGES).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(io)?;
    let mut line = serde_json::to_vec(job).map_err(|e| SfeError::new(ErrorCode::Invalid, e.to_string()))?;
    line.push(b'\n');
    child.stdin.take().ok_or_else(|| SfeError::new(ErrorCode::Io, "Không gửi được danh sách ảnh."))?.write_all(&line).map_err(io)?;
    let stdout = child.stdout.take().ok_or_else(|| SfeError::new(ErrorCode::Io, "Không đọc được kết quả."))?;
    let made: Vec<PathBuf> = BufReader::new(stdout)
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str::<ImageDone>(&l).ok()?.made)
        .map(|w| PathBuf::from(std::ffi::OsString::from_wide(&w)))
        .collect();
    let _ = child.wait();
    let failed = job.sources.len() - made.len();
    Ok((made, failed))
}
