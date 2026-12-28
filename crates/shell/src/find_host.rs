//! Phía app của `sfe-shell-host --find`: chạy một lần tìm, lấy kết quả tới khi xong hoặc hết giờ.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};

pub const FIND: &str = "--find";

#[derive(Serialize, Deserialize)]
pub struct FindRequest {
    /// Câu tìm theo cú pháp của File Explorer.
    pub query: String,
    /// Mã UTF-16 của thư mục tìm; `None` là cả máy.
    pub scope: Option<Vec<u16>>,
    pub limit: u32,
}

/// Chữ thường thì tìm cả trong tên lẫn nội dung; câu có `thuộc_tính:` giữ nguyên cú pháp của Windows.
pub fn aqs(text: &str) -> String {
    if text.contains(':') {
        return text.to_string();
    }
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| w.replace('"', ""))
        .filter(|w| !w.is_empty())
        .map(|w| format!("(System.FileName:~=\"{w}\" OR content:\"{w}\")"))
        .collect();
    words.join(" ")
}

/// Trả về các đường dẫn và việc đã tìm xong hay bị cắt vì hết giờ.
pub fn find(exe: &Path, request: &FindRequest, patience: Duration) -> Result<(Vec<PathBuf>, bool), SfeError> {
    let io = |e: std::io::Error| SfeError::from_io(&e);
    let mut child = Command::new(exe)
        .arg(FIND)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(io)?;
    let mut line = serde_json::to_vec(request).map_err(|e| SfeError::new(ErrorCode::Invalid, e.to_string()))?;
    line.push(b'\n');
    child.stdin.take().ok_or_else(|| SfeError::new(ErrorCode::Io, "Không gửi được câu tìm."))?.write_all(&line).map_err(io)?;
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
    let mut found = Vec::new();
    let complete = loop {
        match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok(line) => {
                if let Ok(wide) = serde_json::from_str::<Vec<u16>>(&line) {
                    found.push(PathBuf::from(OsString::from_wide(&wide)));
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
    if complete && !status.success() && found.is_empty() {
        let mut why = String::new();
        if let Some(mut stderr) = child.stderr.take() {
            let _ = stderr.read_to_string(&mut why);
        }
        return Err(SfeError::new(ErrorCode::Io, format!("Windows không tìm được: {}", why.trim())));
    }
    Ok((found, complete))
}
