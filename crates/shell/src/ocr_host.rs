//! Phía app của `sfe-shell-host --ocr`: đưa danh sách ảnh, nhận chữ của từng ảnh.

use std::io::{BufRead, BufReader, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};

pub const OCR: &str = "--ocr";

/// Một ảnh đã đọc xong; chữ rỗng khi ảnh không có chữ hay không mở được.
#[derive(Serialize, Deserialize)]
pub struct OcrText {
    pub path: Vec<u16>,
    pub text: String,
}

/// Gọi `got` cho từng ảnh đọc xong. `false` khi hết giờ trước khi đọc hết.
pub fn ocr(exe: &Path, images: &[PathBuf], patience: Duration, mut got: impl FnMut(PathBuf, String)) -> Result<bool, SfeError> {
    let io = |e: std::io::Error| SfeError::from_io(&e);
    let mut child = Command::new(exe).arg(OCR).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(io)?;
    let wide: Vec<Vec<u16>> = images.iter().map(|p| p.as_os_str().encode_wide().collect()).collect();
    let mut line = serde_json::to_vec(&wide).map_err(|e| SfeError::new(ErrorCode::Invalid, e.to_string()))?;
    line.push(b'\n');
    child.stdin.take().ok_or_else(|| SfeError::new(ErrorCode::Io, "Không gửi được danh sách ảnh."))?.write_all(&line).map_err(io)?;
    let stdout = child.stdout.take().ok_or_else(|| SfeError::new(ErrorCode::Io, "Không đọc được kết quả."))?;
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let end = Instant::now() + patience;
    let complete = loop {
        match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok(line) => {
                if let Ok(read) = serde_json::from_str::<OcrText>(&line) {
                    got(PathBuf::from(std::ffi::OsString::from_wide(&read.path)), read.text);
                }
            }
            Err(RecvTimeoutError::Disconnected) => break true,
            Err(RecvTimeoutError::Timeout) => break false,
        }
    };
    if !complete {
        let _ = child.kill();
    }
    let status = child.wait().map_err(io)?;
    if complete && !status.success() {
        return Err(SfeError::new(ErrorCode::Unsupported, "Windows trên máy này không đọc được chữ trong ảnh (thiếu gói OCR)."));
    }
    Ok(complete)
}
