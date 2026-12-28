//! Phía app của `sfe-shell-host --find`: chạy một lần tìm, lấy kết quả tới khi xong hoặc hết giờ.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};

use crate::{one_shot, wide};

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
    let mut found = Vec::new();
    let ended = one_shot::run(exe, FIND, request, Stdio::piped(), Some(patience), |path: Vec<u16>| found.push(wide::decode(&path)))?;
    let in_time = ended.in_time;
    if in_time && !ended.ok && found.is_empty() {
        return Err(SfeError::new(ErrorCode::Io, format!("Windows không tìm được: {}", ended.why())));
    }
    Ok((found, in_time))
}
