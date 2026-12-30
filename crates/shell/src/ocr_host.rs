//! App side of `sfe-shell-host --ocr`: sends a list of images and receives text for each one.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};

use crate::{one_shot, wide};

pub const OCR: &str = "--ocr";

/// One finished image; empty text when the image has no text or cannot be opened.
#[derive(Serialize, Deserialize)]
pub struct OcrText {
    pub path: Vec<u16>,
    pub text: String,
}

/// Calls `got` for each completed image. Returns `false` if it timed out before finishing all.
pub fn ocr(exe: &Path, images: &[PathBuf], patience: Duration, mut got: impl FnMut(PathBuf, String)) -> Result<bool, SfeError> {
    let images: Vec<Vec<u16>> = images.iter().map(|p| wide::encode(p)).collect();
    let ended = one_shot::run(exe, OCR, &images, Stdio::null(), Some(patience), |read: OcrText| got(wide::decode(&read.path), read.text))?;
    if ended.in_time && !ended.ok {
        return Err(SfeError::new(ErrorCode::Unsupported, "Windows trên máy này không đọc được chữ trong ảnh (thiếu gói OCR)."));
    }
    Ok(ended.in_time)
}
