//! App-side client for `sfe-shell-host --browse`.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};

use crate::one_shot;

pub const BROWSE: &str = "--browse";

#[derive(Serialize, Deserialize)]
pub enum BrowseRequest {
    Network,
    /// Connected phones and cameras.
    Devices,
    /// Shell-parseable name: path, `\\server`, `ftp://…`, or `::{…}`.
    Folder(String),
    Open(String),
    Copy { items: Vec<String>, dest: String, silent: bool },
    MapDrive,
    UnmapDrive,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellEntry {
    pub name: String,
    pub parsing: String,
    pub folder: bool,
}

/// Run a request and collect the items it prints. Stops after `patience`, keeping partial output.
pub fn browse(exe: &Path, request: &BrowseRequest, patience: Duration) -> Result<Vec<ShellEntry>, SfeError> {
    let mut found = Vec::new();
    let ended = one_shot::run(exe, BROWSE, request, Stdio::piped(), Some(patience), |entry| found.push(entry))?;
    if found.is_empty() && !ended.ok {
        let why = if ended.in_time { ended.why() } else { "quá thời gian chờ".into() };
        return Err(SfeError::new(ErrorCode::Io, format!("Windows không mở được nơi này: {why}")));
    }
    Ok(found)
}

/// Action that opens a Windows dialog: launch and let it run on its own.
pub fn browse_detached(exe: &Path, request: &BrowseRequest) -> Result<(), SfeError> {
    let io = |e: std::io::Error| SfeError::from_io(&e);
    let mut child = one_shot::spawn(exe, BROWSE, Stdio::null()).map_err(io)?;
    one_shot::send(&mut child, request).map_err(io)?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
