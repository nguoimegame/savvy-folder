//! App side of `sfe-shell-host --quality`: sends a list of pictures and receives how sharp and
//! bright each one is.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::quality::Look;

use crate::{one_shot, wide};

pub const QUALITY: &str = "--quality";

/// `look` is `None` when the picture cannot be opened.
#[derive(Serialize, Deserialize)]
pub struct Judged {
    pub path: Vec<u16>,
    pub look: Option<Look>,
}

/// Calls `got` for each completed picture. Returns `false` if it timed out before finishing all.
pub fn quality(exe: &Path, pictures: &[PathBuf], patience: Duration, mut got: impl FnMut(PathBuf, Option<Look>)) -> Result<bool, SfeError> {
    let pictures: Vec<Vec<u16>> = pictures.iter().map(|p| wide::encode(p)).collect();
    let ended = one_shot::run(exe, QUALITY, &pictures, Stdio::null(), Some(patience), |read: Judged| got(wide::decode(&read.path), read.look))?;
    if ended.in_time && !ended.ok {
        return Err(SfeError::new(ErrorCode::Io, "Không đọc được ảnh."));
    }
    Ok(ended.in_time)
}
