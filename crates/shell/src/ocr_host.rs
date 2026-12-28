//! Phía app của `sfe-shell-host --ocr`: đưa danh sách ảnh, nhận chữ của từng ảnh.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};

use crate::{one_shot, wide};

pub const OCR: &str = "--ocr";

/// Một ảnh đã đọc xong; chữ rỗng khi ảnh không có chữ hay không mở được.
#[derive(Serialize, Deserialize)]
pub struct OcrText {
    pub path: Vec<u16>,
    pub text: String,
}

/// Gọi `got` cho từng ảnh đọc xong. `false` khi hết giờ trước khi đọc hết.
pub fn ocr(exe: &Path, images: &[PathBuf], patience: Duration, mut got: impl FnMut(PathBuf, String)) -> Result<bool, SfeError> {
    let images: Vec<Vec<u16>> = images.iter().map(|p| wide::encode(p)).collect();
    let ended = one_shot::run(exe, OCR, &images, Stdio::null(), Some(patience), |read: OcrText| got(wide::decode(&read.path), read.text))?;
    if ended.in_time && !ended.ok {
        return Err(SfeError::new(ErrorCode::Unsupported, "Windows trên máy này không đọc được chữ trong ảnh (thiếu gói OCR)."));
    }
    Ok(ended.in_time)
}
