//! App-side client for `sfe-shell-host --find`: run a search and collect results until completion
//! or timeout.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};

use crate::{one_shot, wide};

pub const FIND: &str = "--find";

#[derive(Serialize, Deserialize)]
pub struct FindRequest {
    /// Query in File Explorer search syntax.
    pub query: String,
    /// UTF-16 code units of the search folder, or `None` for the entire PC.
    pub scope: Option<Vec<u16>>,
    pub limit: u32,
}

/// Plain text searches both names and contents; queries with `property:` keep Windows syntax
/// as is.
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

/// Returns the matching paths and whether the search completed or timed out.
pub fn find(exe: &Path, request: &FindRequest, patience: Duration) -> Result<(Vec<PathBuf>, bool), SfeError> {
    let mut found = Vec::new();
    let ended = one_shot::run(exe, FIND, request, Stdio::piped(), Some(patience), |path: Vec<u16>| found.push(wide::decode(&path)))?;
    let in_time = ended.in_time;
    if in_time && !ended.ok && found.is_empty() {
        return Err(SfeError::new(ErrorCode::Io, format!("Windows không tìm được: {}", ended.why())));
    }
    Ok((found, in_time))
}
