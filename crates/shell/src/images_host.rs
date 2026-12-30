//! App-side client for `sfe-shell-host --images`.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use sfe_core::error::SfeError;

use crate::{one_shot, wide};

pub const IMAGES: &str = "--images";

#[derive(Serialize, Deserialize)]
pub struct ImageJob {
    /// UTF-16 code units of each image path.
    pub sources: Vec<Vec<u16>>,
    /// `jpg`, `png`, or `bmp`.
    pub format: String,
    /// Maximum long edge; 0 keeps the original size.
    pub max_side: u32,
}

#[derive(Serialize, Deserialize)]
pub struct ImageDone {
    /// `None` if this image could not be read or written.
    pub made: Option<Vec<u16>>,
}

/// Newly created files and the count of images that failed.
pub fn convert_images(exe: &Path, job: &ImageJob) -> Result<(Vec<PathBuf>, usize), SfeError> {
    let mut made = Vec::new();
    one_shot::run(exe, IMAGES, job, Stdio::null(), None, |done: ImageDone| {
        made.extend(done.made.map(|path| wide::decode(&path)));
    })?;
    let failed = job.sources.len() - made.len();
    Ok((made, failed))
}
