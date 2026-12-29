//! Phía app của `sfe-shell-host --phash`: đưa danh sách ảnh, nhận dấu vân của từng ảnh.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::similar::Print;

use crate::{one_shot, wide};

pub const PHASH: &str = "--phash";

/// `print` là `None` khi không mở được ảnh.
#[derive(Serialize, Deserialize)]
pub struct Hashed {
    pub path: Vec<u16>,
    pub print: Option<Print>,
}

/// Gọi `got` cho từng ảnh đọc xong. `false` khi hết giờ trước khi đọc hết.
pub fn phash(exe: &Path, images: &[PathBuf], patience: Duration, mut got: impl FnMut(PathBuf, Option<Print>)) -> Result<bool, SfeError> {
    let images: Vec<Vec<u16>> = images.iter().map(|p| wide::encode(p)).collect();
    let ended = one_shot::run(exe, PHASH, &images, Stdio::null(), Some(patience), |read: Hashed| got(wide::decode(&read.path), read.print))?;
    if ended.in_time && !ended.ok {
        return Err(SfeError::new(ErrorCode::Io, "Không đọc được ảnh."));
    }
    Ok(ended.in_time)
}
