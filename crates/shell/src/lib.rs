//! Menu chuột phải của Windows, chạy trong `sfe-shell-host.exe` để extension lỗi không kéo app theo.
//! Hai bên nói chuyện bằng từng dòng JSON qua stdin/stdout.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::{FileOp, Report};

#[derive(Debug, Serialize, Deserialize)]
pub struct MenuItem {
    pub title: String,
    pub children: Vec<MenuItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MenuOutcome {
    Invoked,
    Cancelled,
    /// Người dùng chọn lệnh mà app tự chạy để còn hoàn tác được; menu chưa làm gì cả.
    Delete,
    Paste,
    Rename,
}

/// Đường dẫn đi dưới dạng mã UTF-16 để tên lạ không bị hỏng.
#[derive(Serialize, Deserialize)]
pub struct Request {
    pub show: bool,
    /// Mở mục đầu tiên bằng chương trình mặc định, như bấm đúp.
    pub open: bool,
    pub paths: Vec<Vec<u16>>,
    pub at: Option<(i32, i32)>,
}

impl Request {
    pub fn paths(&self) -> Vec<PathBuf> {
        self.paths.iter().map(|w| PathBuf::from(OsString::from_wide(w))).collect()
    }
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    Items(Vec<MenuItem>),
    Outcome(MenuOutcome),
    Error(SfeError),
}

#[link(name = "user32")]
unsafe extern "system" {
    fn AllowSetForegroundWindow(process_id: u32) -> i32;
}

struct Proc {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Drop for Proc {
    fn drop(&mut self) {
        // Đóng stdin là đủ để host tự thoát; không chờ để khỏi treo app.
        let _ = self.child.try_wait();
    }
}

pub struct ShellHost {
    exe: PathBuf,
    proc: Mutex<Option<Proc>>,
}

fn host_error(what: impl std::fmt::Display) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Menu của Windows gặp lỗi: {what}"))
}

impl ShellHost {
    pub fn new(exe: PathBuf) -> Self {
        Self { exe, proc: Mutex::new(None) }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Proc>> {
        self.proc.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn spawn(&self) -> Result<Proc, SfeError> {
        let mut child = Command::new(&self.exe)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(host_error)?;
        let stdin = child.stdin.take().ok_or_else(|| host_error("thiếu stdin"))?;
        let stdout = BufReader::new(child.stdout.take().ok_or_else(|| host_error("thiếu stdout"))?);
        Ok(Proc { child, stdin, stdout })
    }

    /// Host đang chờ người dùng ở một menu, hoặc đã treo: báo bận thay vì xếp hàng mãi.
    fn free_host(&self) -> Result<MutexGuard<'_, Option<Proc>>, SfeError> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match self.proc.try_lock() {
                Ok(slot) => return Ok(slot),
                Err(TryLockError::Poisoned(poisoned)) => return Ok(poisoned.into_inner()),
                Err(TryLockError::WouldBlock) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
                Err(TryLockError::WouldBlock) => {
                    return Err(SfeError::new(
                        ErrorCode::Io,
                        "Menu của Windows đang bận (có thể đang chạy một lệnh). Đợi rồi thử lại, hoặc mở lại app.",
                    ));
                }
            }
        }
    }

    /// Khởi động sẵn host, để extension nạp xong trước khi người dùng bấm phải lần đầu.
    /// Lỗi thì bỏ qua: lần gọi sau tự khởi động lại và báo lỗi nếu có.
    pub fn start(&self) {
        let mut slot = self.lock();
        if slot.is_none() {
            *slot = self.spawn().ok();
        }
    }

    fn request(&self, show: bool, open: bool, paths: &[PathBuf], at: Option<(i32, i32)>) -> Result<Reply, SfeError> {
        let paths = paths.iter().map(|p| p.as_os_str().encode_wide().collect()).collect();
        let mut line = serde_json::to_string(&Request { show, open, paths, at }).map_err(host_error)?;
        line.push('\n');

        let mut slot = self.free_host()?;
        // Host đã chết từ trước thì khởi động lại.
        if slot.as_mut().is_some_and(|p| !matches!(p.child.try_wait(), Ok(None))) {
            *slot = None;
        }
        let proc = match slot.as_mut() {
            Some(proc) => proc,
            None => slot.insert(self.spawn()?),
        };
        if show || open {
            unsafe { AllowSetForegroundWindow(proc.child.id()) };
        }
        let mut answer = String::new();
        let talked = proc
            .stdin
            .write_all(line.as_bytes())
            .and_then(|()| proc.stdin.flush())
            .and_then(|()| proc.stdout.read_line(&mut answer));
        match talked {
            Ok(read) if read > 0 => serde_json::from_str(&answer).map_err(host_error),
            // Không tự thử lại: gọi lại một lệnh vừa làm host sập có thể chạy nó hai lần.
            _ => {
                *slot = None;
                Err(host_error("tiến trình phụ đã dừng"))
            }
        }
    }

    pub fn list(&self, paths: &[PathBuf]) -> Result<Vec<MenuItem>, SfeError> {
        match self.request(false, false, paths, None)? {
            Reply::Items(items) => Ok(items),
            Reply::Error(e) => Err(e),
            Reply::Outcome(_) => Err(host_error("trả lời sai loại")),
        }
    }

    pub fn show(&self, paths: &[PathBuf], at: Option<(i32, i32)>) -> Result<MenuOutcome, SfeError> {
        match self.request(true, false, paths, at)? {
            Reply::Outcome(outcome) => Ok(outcome),
            Reply::Error(e) => Err(e),
            Reply::Items(_) => Err(host_error("trả lời sai loại")),
        }
    }

    /// Mở bằng chương trình mặc định. Chạy trong host để chương trình lỗi không kéo app theo.
    pub fn open(&self, path: &Path) -> Result<(), SfeError> {
        match self.request(false, true, &[path.to_path_buf()], None)? {
            Reply::Outcome(_) => Ok(()),
            Reply::Error(e) => Err(e),
            Reply::Items(_) => Err(host_error("trả lời sai loại")),
        }
    }

    #[doc(hidden)]
    pub fn kill_for_test(&self) {
        if let Some(proc) = self.lock().as_mut() {
            let _ = proc.child.kill();
            let _ = proc.child.wait();
        }
    }
}

/// Một lệnh thao tác file cho `sfe-shell-host.exe --op`.
#[derive(Debug, Serialize, Deserialize)]
pub struct OpRequest {
    pub ops: Vec<FileOp>,
    /// Cửa sổ làm chủ các hộp thoại; 0 là không có.
    pub owner: isize,
    /// Không bao giờ xóa vĩnh viễn: mục không vào Thùng rác được thì bỏ.
    pub recycle_only: bool,
    /// Không hiện hộp thoại nào. Chỉ test dùng.
    pub silent: bool,
}

/// Chạy lệnh trong một tiến trình riêng, để chép lâu không chặn menu và extension lỗi không kéo app
/// theo. Không tự thử lại: lệnh có thể đã chạy một phần.
pub fn run_op(exe: &Path, request: &OpRequest) -> Result<Report, SfeError> {
    let failed = |what: String| SfeError::new(ErrorCode::Io, format!("Thao tác file gặp lỗi: {what}"));
    let mut line = serde_json::to_string(request).map_err(|e| failed(e.to_string()))?;
    line.push('\n');
    let mut child = Command::new(exe)
        .arg("--op")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| failed(e.to_string()))?;
    unsafe { AllowSetForegroundWindow(child.id()) };
    let mut answer = String::new();
    let talked = child
        .stdin
        .take()
        .ok_or_else(|| std::io::Error::other("thiếu stdin"))
        .and_then(|mut stdin| stdin.write_all(line.as_bytes()))
        .and_then(|()| {
            let stdout = child.stdout.take().ok_or_else(|| std::io::Error::other("thiếu stdout"))?;
            BufReader::new(stdout).read_line(&mut answer)
        });
    let _ = child.wait();
    match talked {
        Ok(read) if read > 0 => serde_json::from_str(&answer).map_err(|e| failed(e.to_string())),
        _ => Err(failed("tiến trình phụ đã dừng".into())),
    }
}

/// `sfe-shell-host.exe` nằm cạnh file chạy của app.
pub fn host_beside(exe: &Path) -> PathBuf {
    exe.with_file_name("sfe-shell-host.exe")
}
