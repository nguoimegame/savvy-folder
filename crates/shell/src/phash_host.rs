//! App side of `sfe-shell-host --phash`: sends a list of images and receives each image's
//! fingerprint.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::similar::Print;

use crate::{one_shot, wide};

pub const PHASH: &str = "--phash";

/// `print` is `None` when the image cannot be opened.
#[derive(Serialize, Deserialize)]
pub struct Hashed {
    pub path: Vec<u16>,
    pub print: Option<Print>,
}

/// Calls `got` for each completed image. Returns `false` if it timed out before finishing all.
pub fn phash(exe: &Path, images: &[PathBuf], patience: Duration, mut got: impl FnMut(PathBuf, Option<Print>)) -> Result<bool, SfeError> {
    let images: Vec<Vec<u16>> = images.iter().map(|p| wide::encode(p)).collect();
    let ended = one_shot::run(exe, PHASH, &images, Stdio::null(), Some(patience), |read: Hashed| got(wide::decode(&read.path), read.print))?;
    if ended.in_time && !ended.ok {
        return Err(SfeError::new(ErrorCode::Io, "Không đọc được ảnh."));
    }
    Ok(ended.in_time)
}
