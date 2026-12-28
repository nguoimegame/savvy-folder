//! Menu chuột phải của Windows, chạy trong `sfe-shell-host.exe` để extension lỗi không kéo app theo.
//! Hai bên nói chuyện bằng từng dòng JSON qua stdin/stdout.

pub mod paths;
mod drag;
mod templates;
mod find_host;
mod holders;
mod images_host;
mod ocr_host;
mod browse_host;
mod recycle;
mod thumb_host;

pub use drag::drag;
pub use browse_host::{BROWSE, BrowseRequest, ShellEntry, browse, browse_detached};
pub use find_host::{FIND, FindRequest, aqs, find};
pub use ocr_host::{OCR, OcrText, ocr};
pub use holders::holders;
pub use images_host::{IMAGES, ImageDone, ImageJob, convert_images};
pub use recycle::empty_recycle_bin;
pub use templates::{Template, new_templates};
pub use thumb_host::{Details, THUMBS, ThumbHost, ThumbReply, ThumbRequest, Props, PropsAsk};

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::{FileOp, Report};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MenuItem {
    /// Số để chạy lệnh qua `ShellHost::invoke`; 0 là không chạy được (vạch ngăn, menu con).
    pub id: u32,
    pub title: String,
    pub separator: bool,
    pub disabled: bool,
    pub checked: bool,
    /// Ảnh PNG dạng `data:`. Chỉ có khi nạp bằng `load`.
    pub icon: Option<String>,
    pub children: Vec<MenuItem>,
}

/// Các lệnh của một menu mà host đang giữ. `token` phân biệt với menu nạp trước hay sau đó.
#[derive(Debug, Serialize)]
pub struct LoadedMenu {
    pub token: u32,
    pub items: Vec<MenuItem>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// Đọc tên mọi mục trong menu. Chỉ test dùng.
    List,
    /// Hiện menu của Windows và chờ người dùng.
    Show,
    /// Đọc các lệnh mà app không tự có, và giữ menu lại để `Invoke`.
    Load { token: u32 },
    Invoke { token: u32, id: u32 },
    Release { token: u32 },
    /// Mở mục đầu tiên bằng chương trình mặc định, như bấm đúp.
    Open,
    Properties,
    /// Chạy một lệnh của Windows theo tên trên các mục.
    Verb(WinVerb),
    /// Hộp thoại "Mở bằng" cho mục đầu tiên.
    OpenWith,
    /// Gửi các mục còn lại vào mục đầu tiên (một đích trong thư mục SendTo).
    SendTo,
    /// Menu của Windows khi bấm phải vào vùng trống của thư mục đầu tiên.
    Background,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WinVerb {
    Share,
    Eject,
    Format,
}

/// Đường dẫn đi dưới dạng mã UTF-16 để tên lạ không bị hỏng.
#[derive(Serialize, Deserialize)]
pub struct Request {
    pub action: Action,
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

/// Tham số để host chỉ mở file và hộp thoại, không nạp sẵn extension cho menu.
pub const DIRECT: &str = "--direct";

type Slot = Mutex<Option<Proc>>;

pub struct ShellHost {
    exe: PathBuf,
    menu: Slot,
    /// Mở file và Thuộc tính có tiến trình riêng: nạp menu có thể mất cả giây.
    direct: Slot,
    /// Số của lần nạp menu mới nhất.
    loads: AtomicU32,
}

fn host_error(what: impl std::fmt::Display) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Menu của Windows gặp lỗi: {what}"))
}

fn lock(slot: &Slot) -> MutexGuard<'_, Option<Proc>> {
    slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Host đang chờ người dùng ở một menu, hoặc đã treo: báo bận thay vì xếp hàng mãi.
fn free_host(slot: &Slot, patience: Duration) -> Result<MutexGuard<'_, Option<Proc>>, SfeError> {
    let deadline = Instant::now() + patience;
    loop {
        match slot.try_lock() {
            Ok(slot) => return Ok(slot),
            Err(TryLockError::Poisoned(poisoned)) => return Ok(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Err(TryLockError::WouldBlock) => {
                return Err(SfeError::new(
                    ErrorCode::Io,
                    "Menu của Windows đang bận (có thể đang chạy một lệnh). Đợi rồi thử lại, hoặc mở lại app.",
                ));
            }
        }
    }
}

impl ShellHost {
    pub fn new(exe: PathBuf) -> Self {
        Self { exe, menu: Mutex::new(None), direct: Mutex::new(None), loads: AtomicU32::new(0) }
    }

    fn spawn(&self, direct: bool) -> Result<Proc, SfeError> {
        let mut child = Command::new(&self.exe)
            .args(direct.then_some(DIRECT))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(host_error)?;
        let stdin = child.stdin.take().ok_or_else(|| host_error("thiếu stdin"))?;
        let stdout = BufReader::new(child.stdout.take().ok_or_else(|| host_error("thiếu stdout"))?);
        Ok(Proc { child, stdin, stdout })
    }

    /// Khởi động sẵn host, để extension nạp xong trước khi người dùng bấm phải lần đầu.
    /// Lỗi thì bỏ qua: lần gọi sau tự khởi động lại và báo lỗi nếu có.
    pub fn start(&self) {
        for (slot, direct) in [(&self.direct, true), (&self.menu, false)] {
            let mut slot = lock(slot);
            if slot.is_none() {
                *slot = self.spawn(direct).ok();
            }
        }
    }

    fn request(&self, action: Action, paths: &[PathBuf], at: Option<(i32, i32)>) -> Result<Reply, SfeError> {
        let paths = paths.iter().map(|p| p.as_os_str().encode_wide().collect()).collect();
        let mut line = serde_json::to_string(&Request { action, paths, at }).map_err(host_error)?;
        line.push('\n');

        let direct = matches!(action, Action::Open | Action::Properties);
        // Nạp chạy ngầm nên chờ lâu được; các lệnh khác thì chờ vừa đủ cho lần nạp đầu tiên xong.
        let patience = Duration::from_secs(if matches!(action, Action::Load { .. }) { 15 } else { 4 });
        let mut slot = free_host(if direct { &self.direct } else { &self.menu }, patience)?;
        if let Action::Load { token } = action {
            // Đã bấm phải chỗ khác trong lúc chờ: khỏi nạp menu không còn ai xem.
            if self.loads.load(Ordering::Relaxed) != token {
                return Err(expired());
            }
        }
        // Host đã chết từ trước thì khởi động lại.
        if slot.as_mut().is_some_and(|p| !matches!(p.child.try_wait(), Ok(None))) {
            *slot = None;
        }
        let proc = match slot.as_mut() {
            Some(proc) => proc,
            // Host mới không giữ menu nào.
            None if matches!(action, Action::Invoke { .. } | Action::Release { .. }) => return Err(expired()),
            None => slot.insert(self.spawn(direct)?),
        };
        if direct || matches!(action, Action::Show | Action::Invoke { .. } | Action::Verb(_) | Action::OpenWith | Action::SendTo | Action::Background) {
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

    fn items(&self, action: Action, paths: &[PathBuf]) -> Result<Vec<MenuItem>, SfeError> {
        match self.request(action, paths, None)? {
            Reply::Items(items) => Ok(items),
            Reply::Error(e) => Err(e),
            Reply::Outcome(_) => Err(host_error("trả lời sai loại")),
        }
    }

    fn outcome(&self, action: Action, paths: &[PathBuf], at: Option<(i32, i32)>) -> Result<MenuOutcome, SfeError> {
        match self.request(action, paths, at)? {
            Reply::Outcome(outcome) => Ok(outcome),
            Reply::Error(e) => Err(e),
            Reply::Items(_) => Err(host_error("trả lời sai loại")),
        }
    }

    pub fn list(&self, paths: &[PathBuf]) -> Result<Vec<MenuItem>, SfeError> {
        self.items(Action::List, paths)
    }

    pub fn show(&self, paths: &[PathBuf], at: Option<(i32, i32)>) -> Result<MenuOutcome, SfeError> {
        self.outcome(Action::Show, paths, at)
    }

    /// Đọc các lệnh mà app không tự có. Host chỉ giữ menu của lần nạp mới nhất.
    pub fn load(&self, paths: &[PathBuf]) -> Result<LoadedMenu, SfeError> {
        let token = self.loads.fetch_add(1, Ordering::Relaxed) + 1;
        Ok(LoadedMenu { token, items: self.items(Action::Load { token }, paths)? })
    }

    /// Chạy một lệnh của menu đã nạp, trên chính các file lúc nạp. Mỗi menu chỉ chạy được một lệnh.
    pub fn invoke(&self, token: u32, id: u32) -> Result<MenuOutcome, SfeError> {
        self.outcome(Action::Invoke { token, id }, &[], None)
    }

    /// Bỏ menu đã nạp, để extension không giữ file lâu hơn cần thiết.
    pub fn release(&self, token: u32) -> Result<(), SfeError> {
        self.outcome(Action::Release { token }, &[], None).map(drop)
    }

    /// Mở bằng chương trình mặc định. Chạy trong host để chương trình lỗi không kéo app theo.
    pub fn open(&self, path: &Path) -> Result<(), SfeError> {
        self.outcome(Action::Open, &[path.to_path_buf()], None).map(drop)
    }

    pub fn verb(&self, verb: WinVerb, paths: &[PathBuf]) -> Result<(), SfeError> {
        self.outcome(Action::Verb(verb), paths, None).map(drop)
    }

    pub fn open_with(&self, path: &Path) -> Result<(), SfeError> {
        self.outcome(Action::OpenWith, &[path.to_path_buf()], None).map(drop)
    }

    pub fn send_to(&self, target: &Path, paths: &[PathBuf]) -> Result<(), SfeError> {
        let all: Vec<PathBuf> = std::iter::once(target.to_path_buf()).chain(paths.iter().cloned()).collect();
        self.outcome(Action::SendTo, &all, None).map(drop)
    }

    pub fn background_menu(&self, folder: &Path) -> Result<MenuOutcome, SfeError> {
        self.outcome(Action::Background, &[folder.to_path_buf()], None)
    }

    /// Hộp thoại Thuộc tính của Windows; không chờ người dùng đóng nó.
    pub fn properties(&self, paths: &[PathBuf]) -> Result<(), SfeError> {
        self.outcome(Action::Properties, paths, None).map(drop)
    }

    #[doc(hidden)]
    pub fn kill_for_test(&self) {
        if let Some(proc) = lock(&self.menu).as_mut() {
            let _ = proc.child.kill();
            let _ = proc.child.wait();
        }
    }
}

/// Menu mà lệnh này thuộc về không còn nữa.
pub fn expired() -> SfeError {
    SfeError::new(ErrorCode::NotFound, "Menu này đã cũ. Bấm phải lại rồi chọn.")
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
