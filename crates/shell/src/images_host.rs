//! Phía app của `sfe-shell-host --images`.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use sfe_core::error::SfeError;

use crate::{one_shot, wide};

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
    let mut made = Vec::new();
    one_shot::run(exe, IMAGES, job, Stdio::null(), None, |done: ImageDone| {
        made.extend(done.made.map(|path| wide::decode(&path)));
    })?;
    let failed = job.sources.len() - made.len();
    Ok((made, failed))
}
