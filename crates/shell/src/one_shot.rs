//! Phía app của các chế độ chạy một việc rồi thoát: gửi một yêu cầu, nhận mỗi kết quả một dòng JSON.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStderr, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;
use sfe_core::error::SfeError;

pub(crate) fn spawn(exe: &Path, mode: &str, stderr: Stdio) -> std::io::Result<Child> {
    Command::new(exe).arg(mode).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(stderr).spawn()
}

/// Gửi yêu cầu rồi đóng stdin.
pub(crate) fn send(child: &mut Child, request: &impl Serialize) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(request)?;
    line.push(b'\n');
    child.stdin.take().ok_or_else(|| std::io::Error::other("thiếu stdin"))?.write_all(&line)
}

/// Đọc từng dòng trong một luồng riêng, để bên chờ đặt được hạn giờ.
pub(crate) fn lines(stdout: ChildStdout) -> Receiver<String> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    rx
}

/// Tiến trình phụ đã dừng thế nào.
pub(crate) struct Ended {
    /// `false`: quá giờ nên bị dừng giữa chừng.
    pub(crate) in_time: bool,
    /// Chạy hết và không báo lỗi.
    pub(crate) ok: bool,
    stderr: Option<ChildStderr>,
}

impl Ended {
    /// Lời báo lỗi của Windows; rỗng khi `run` không giữ stderr.
    pub(crate) fn why(self) -> String {
        let mut why = String::new();
        if let Some(mut stderr) = self.stderr {
            let _ = stderr.read_to_string(&mut why);
        }
        why.trim().to_string()
    }
}

/// Chạy một yêu cầu, đưa từng kết quả cho `got`. Quá `patience` thì dừng tiến trình phụ; `None` là
/// chờ tới khi xong.
pub(crate) fn run<T: DeserializeOwned>(
    exe: &Path,
    mode: &str,
    request: &impl Serialize,
    stderr: Stdio,
    patience: Option<Duration>,
    mut got: impl FnMut(T),
) -> Result<Ended, SfeError> {
    let io = |e: std::io::Error| SfeError::from_io(&e);
    let mut child = spawn(exe, mode, stderr).map_err(io)?;
    send(&mut child, request).map_err(io)?;
    let answers = lines(child.stdout.take().ok_or_else(|| io(std::io::Error::other("thiếu stdout")))?);
    let end = patience.map(|patience| Instant::now() + patience);
    let in_time = loop {
        let answer = match end {
            Some(end) => answers.recv_timeout(end.saturating_duration_since(Instant::now())),
            None => answers.recv().map_err(RecvTimeoutError::from),
        };
        match answer {
            Ok(line) => {
                if let Ok(answer) = serde_json::from_str(&line) {
                    got(answer);
                }
            }
            Err(RecvTimeoutError::Disconnected) => break true,
            Err(RecvTimeoutError::Timeout) => break false,
        }
    };
    if !in_time {
        let _ = child.kill();
    }
    let status = child.wait().map_err(io)?;
    Ok(Ended { in_time, ok: in_time && status.success(), stderr: child.stderr.take() })
}
