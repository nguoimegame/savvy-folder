//! Phía app của `sfe-shell-host --browse`.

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
    /// Điện thoại, máy ảnh đang cắm.
    Devices,
    /// Tên mà Shell đọc được: đường dẫn, `\\máy`, `ftp://…`, `::{…}`.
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

/// Chạy một yêu cầu rồi lấy các mục nó in ra. Quá `patience` thì dừng và giữ phần đã có.
pub fn browse(exe: &Path, request: &BrowseRequest, patience: Duration) -> Result<Vec<ShellEntry>, SfeError> {
    let mut found = Vec::new();
    let ended = one_shot::run(exe, BROWSE, request, Stdio::piped(), Some(patience), |entry| found.push(entry))?;
    if found.is_empty() && !ended.ok {
        let why = if ended.in_time { ended.why() } else { "quá thời gian chờ".into() };
        return Err(SfeError::new(ErrorCode::Io, format!("Windows không mở được nơi này: {why}")));
    }
    Ok(found)
}

/// Việc có hộp thoại của Windows: khởi chạy rồi để nó tự sống.
pub fn browse_detached(exe: &Path, request: &BrowseRequest) -> Result<(), SfeError> {
    let io = |e: std::io::Error| SfeError::from_io(&e);
    let mut child = one_shot::spawn(exe, BROWSE, Stdio::null()).map_err(io)?;
    one_shot::send(&mut child, request).map_err(io)?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
