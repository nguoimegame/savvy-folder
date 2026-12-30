//! App side of the context menu: keeps the helper process running, sends one request at a time,
//! and waits for the reply.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::sync::lock;

use crate::{allow_foreground, wide};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MenuItem {
    /// Command ID for `ShellHost::invoke`; 0 means non-invocable (separator, submenu).
    pub id: u32,
    pub title: String,
    pub separator: bool,
    pub disabled: bool,
    pub checked: bool,
    /// PNG image as a `data:` URL. Only present when loaded via `load`.
    pub icon: Option<String>,
    pub children: Vec<MenuItem>,
}

/// Commands of a menu held by the host. `token` distinguishes it from earlier or later menu loads.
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
    /// User picked a command the app runs itself so it stays undoable; the menu did nothing.
    Delete,
    Paste,
    Rename,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// Reads names of every item in the menu. Tests only.
    List,
    /// Shows the Windows menu and waits for the user.
    Show,
    /// Reads commands the app does not provide itself, and keeps the menu alive for `Invoke`.
    Load { token: u32 },
    Invoke { token: u32, id: u32 },
    Release { token: u32 },
    /// Opens the first item with its default program, like double-clicking.
    Open,
    Properties,
    /// Runs a Windows command by name on the items.
    Verb(WinVerb),
    /// "Open with" dialog for the first item.
    OpenWith,
    /// Sends the remaining items to the first item (a target in the SendTo folder).
    SendTo,
    /// Windows context menu when right-clicking the empty background of the first folder.
    Background,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WinVerb {
    Share,
    Eject,
    Format,
}

/// Paths are sent as UTF-16 code units so unusual filenames are not corrupted.
#[derive(Serialize, Deserialize)]
pub struct Request {
    pub action: Action,
    pub paths: Vec<Vec<u16>>,
    pub at: Option<(i32, i32)>,
}

impl Request {
    pub fn paths(&self) -> Vec<PathBuf> {
        self.paths.iter().map(|w| wide::decode(w)).collect()
    }
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    Items(Vec<MenuItem>),
    Outcome(MenuOutcome),
    Error(SfeError),
}

struct Proc {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Drop for Proc {
    fn drop(&mut self) {
        // Closing stdin is enough for the host to exit on its own; don't wait so the app doesn't hang.
        let _ = self.child.try_wait();
    }
}

/// Argument so the host only opens files and dialogs without preloading menu extensions.
pub const DIRECT: &str = "--direct";

type Slot = Mutex<Option<Proc>>;

pub struct ShellHost {
    exe: PathBuf,
    menu: Slot,
    /// Opening files and Properties use a separate process: loading menus can take a full second.
    direct: Slot,
    /// Number of the most recent menu load.
    loads: AtomicU32,
}

fn host_error(what: impl std::fmt::Display) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Menu của Windows gặp lỗi: {what}"))
}

/// Host is waiting on the user in a menu, or hung: report busy instead of queuing forever.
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

    /// Starts the host ahead of time so extensions finish loading before the first right-click.
    /// Errors are ignored: a later call restarts it and reports any error.
    pub fn start(&self) {
        for (slot, direct) in [(&self.direct, true), (&self.menu, false)] {
            let mut slot = lock(slot);
            if slot.is_none() {
                *slot = self.spawn(direct).ok();
            }
        }
    }

    fn request(&self, action: Action, paths: &[PathBuf], at: Option<(i32, i32)>) -> Result<Reply, SfeError> {
        let paths = paths.iter().map(|p| wide::encode(p)).collect();
        let mut line = serde_json::to_string(&Request { action, paths, at }).map_err(host_error)?;
        line.push('\n');

        let direct = matches!(action, Action::Open | Action::Properties);
        // Load runs in the background so it can wait longer; other commands wait just long enough for the
        // first load to finish.
        let patience = Duration::from_secs(if matches!(action, Action::Load { .. }) { 15 } else { 4 });
        let mut slot = free_host(if direct { &self.direct } else { &self.menu }, patience)?;
        if let Action::Load { token } = action {
            // User already right-clicked elsewhere while waiting: skip loading a menu nobody is viewing.
            if self.loads.load(Ordering::Relaxed) != token {
                return Err(expired());
            }
        }
        // Restart the host if it already exited.
        if slot.as_mut().is_some_and(|p| !matches!(p.child.try_wait(), Ok(None))) {
            *slot = None;
        }
        let proc = match slot.as_mut() {
            Some(proc) => proc,
            // A new host holds no menu.
            None if matches!(action, Action::Invoke { .. } | Action::Release { .. }) => return Err(expired()),
            None => slot.insert(self.spawn(direct)?),
        };
        if direct || matches!(action, Action::Show | Action::Invoke { .. } | Action::Verb(_) | Action::OpenWith | Action::SendTo | Action::Background) {
            allow_foreground(&proc.child);
        }
        let mut answer = String::new();
        let talked = proc
            .stdin
            .write_all(line.as_bytes())
            .and_then(|()| proc.stdin.flush())
            .and_then(|()| proc.stdout.read_line(&mut answer));
        match talked {
            Ok(read) if read > 0 => serde_json::from_str(&answer).map_err(host_error),
            // Do not auto-retry: re-running a command that just crashed the host could execute it twice.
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

    /// Reads commands the app does not provide itself. The host only keeps the most recently loaded
    /// menu.
    pub fn load(&self, paths: &[PathBuf]) -> Result<LoadedMenu, SfeError> {
        let token = self.loads.fetch_add(1, Ordering::Relaxed) + 1;
        Ok(LoadedMenu { token, items: self.items(Action::Load { token }, paths)? })
    }

    /// Runs a command from the loaded menu on the exact files it was loaded for. Each menu can run
    /// only one command.
    pub fn invoke(&self, token: u32, id: u32) -> Result<MenuOutcome, SfeError> {
        self.outcome(Action::Invoke { token, id }, &[], None)
    }

    /// Releases the loaded menu so extensions do not hold files longer than needed.
    pub fn release(&self, token: u32) -> Result<(), SfeError> {
        self.outcome(Action::Release { token }, &[], None).map(drop)
    }

    /// Opens with the default program. Runs in the host so a crashing program cannot take the app down.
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

    /// Windows Properties dialog; does not wait for the user to close it.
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

/// The menu this command belongs to no longer exists.
pub fn expired() -> SfeError {
    SfeError::new(ErrorCode::NotFound, "Menu này đã cũ. Bấm phải lại rồi chọn.")
}
