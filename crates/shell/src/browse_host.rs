//! Phía app của `sfe-shell-host --browse`.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};

pub const BROWSE: &str = "--browse";

#[derive(Serialize, Deserialize)]
pub enum BrowseRequest {
    Computer,
    Network,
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

fn start(exe: &Path, request: &BrowseRequest) -> Result<Child, SfeError> {
    let io = |e: std::io::Error| SfeError::from_io(&e);
    let mut child = Command::new(exe)
        .arg(BROWSE)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(io)?;
    let mut line = serde_json::to_vec(request).map_err(|e| SfeError::new(ErrorCode::Invalid, e.to_string()))?;
    line.push(b'\n');
    child.stdin.take().ok_or_else(|| SfeError::new(ErrorCode::Io, "Không gửi được yêu cầu."))?.write_all(&line).map_err(io)?;
    Ok(child)
}

/// Chạy một yêu cầu rồi lấy các mục nó in ra. Quá `patience` thì dừng và giữ phần đã có.
pub fn browse(exe: &Path, request: &BrowseRequest, patience: Duration) -> Result<Vec<ShellEntry>, SfeError> {
    let mut child = start(exe, request)?;
    let stdout = child.stdout.take().ok_or_else(|| SfeError::new(ErrorCode::Io, "Không đọc được trả lời."))?;
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let end = Instant::now() + patience;
    let mut found = Vec::new();
    let finished = loop {
        match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok(line) => found.extend(serde_json::from_str::<ShellEntry>(&line).ok()),
            Err(RecvTimeoutError::Disconnected) => break true,
            Err(RecvTimeoutError::Timeout) => break false,
        }
    };
    if !finished {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| SfeError::from_io(&e))?;
    if found.is_empty() && !(finished && status.success()) {
        let mut why = String::new();
        if let Some(mut stderr) = child.stderr.take() {
            let _ = stderr.read_to_string(&mut why);
        }
        let why = if finished { why.trim().to_string() } else { "quá thời gian chờ".into() };
        return Err(SfeError::new(ErrorCode::Io, format!("Windows không mở được nơi này: {why}")));
    }
    Ok(found)
}

/// Việc có hộp thoại của Windows: khởi chạy rồi để nó tự sống.
pub fn browse_detached(exe: &Path, request: &BrowseRequest) -> Result<(), SfeError> {
    let mut child = start(exe, request)?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
