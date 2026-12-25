//! Chạy `IFileOperation` của Windows trong tiến trình phụ và ghi lại những việc nó báo đã xong.

use std::cell::RefCell;
use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::{Done, FileOp, Report, check_name, stamp};
use sfe_core::path::{exact, plain};
use sfe_shell::OpRequest;
use windows::Win32::Foundation::{E_ABORT, HWND};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::UI::Shell::*;
use windows::core::{HRESULT, PCWSTR, Ref, implement};

pub fn run() {
    let mut line = String::new();
    let report = match std::io::stdin().lock().read_line(&mut line) {
        Ok(_) => match serde_json::from_str::<OpRequest>(&line) {
            Ok(request) => perform(&request),
            Err(e) => failed(SfeError::new(ErrorCode::Invalid, e.to_string())),
        },
        Err(e) => failed(SfeError::from_io(&e)),
    };
    let mut out = std::io::stdout().lock();
    // App đã đóng thì không còn ai nhận; lệnh vẫn đã chạy xong.
    let _ = serde_json::to_writer(&mut out, &report);
    let _ = out.write_all(b"\n");
    let _ = out.flush();
}

fn failed(error: SfeError) -> Report {
    Report { error: Some(error), ..Report::default() }
}

fn win_error(e: windows::core::Error) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Windows không làm được: {}", e.message()))
}

/// Việc đã xong, chưa có dấu: thư mục có thể còn đang được điền cho tới khi cả lệnh xong.
enum Raw {
    Renamed(PathBuf, PathBuf),
    Created(PathBuf),
    Copied(PathBuf, bool),
    Moved(PathBuf, PathBuf, bool),
    Deleted(PathBuf, Option<PathBuf>),
}

#[derive(Default)]
struct State {
    done: Vec<Raw>,
    /// Đích đã có sẵn mà việc sắp chạy nhắm tới.
    existing: Option<PathBuf>,
}

fn wide(path: &Path) -> Vec<u16> {
    // Shell chỉ nhận dấu gạch ngược.
    plain(path).as_os_str().encode_wide().map(|c| if c == u16::from(b'/') { u16::from(b'\\') } else { c }).chain([0]).collect()
}

fn item(path: &Path) -> Result<IShellItem, SfeError> {
    let name = wide(path);
    unsafe { SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None) }
        .map_err(|_| SfeError::new(ErrorCode::NotFound, "Không tìm thấy file hoặc thư mục."))
}

fn path_of(item: Ref<IShellItem>) -> Option<PathBuf> {
    let item = item.as_ref()?;
    unsafe {
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = PathBuf::from(OsString::from_wide(name.as_wide()));
        CoTaskMemFree(Some(name.0.cast_const().cast()));
        Some(path)
    }
}

fn exists(path: &Path) -> bool {
    exact(path).symlink_metadata().is_ok()
}

fn same_name(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// Lấy một mục ra khỏi Thùng rác bằng lệnh di chuyển thì file thông tin `$I` của nó còn lại.
fn forget(moved: &Path) {
    let in_bin = moved.components().any(|c| c.as_os_str().eq_ignore_ascii_case("$Recycle.Bin"));
    let info = moved.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("$R"));
    if in_bin
        && !exists(moved)
        && let Some(rest) = info
    {
        let _ = std::fs::remove_file(moved.with_file_name(format!("$I{rest}")));
    }
}

#[implement(IFileOperationProgressSink)]
struct Sink {
    state: Rc<RefCell<State>>,
    recycle_only: bool,
}

impl Sink_Impl {
    /// Nhớ đích nếu nó đã có sẵn, để biết việc sau đó có ghi đè hay gộp không.
    fn aim(&self, source: Ref<IShellItem>, folder: Ref<IShellItem>, name: &PCWSTR) {
        let name = unsafe { name.as_wide() };
        let name = if name.is_empty() {
            path_of(source).and_then(|p| p.file_name().map(OsString::from))
        } else {
            Some(OsString::from_wide(name))
        };
        let target = path_of(folder).zip(name).map(|(dir, name)| dir.join(name));
        self.state.borrow_mut().existing = target.filter(|t| exists(t));
    }

    fn replaced(&self, to: &Path) -> bool {
        self.state.borrow_mut().existing.take().is_some_and(|old| same_name(&old, to))
    }

    fn push(&self, raw: Raw) {
        self.state.borrow_mut().done.push(raw);
    }
}

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn StartOperations(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, item: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> {
        if hr.is_ok()
            && let Some((from, to)) = path_of(item).zip(path_of(new))
        {
            self.push(Raw::Renamed(from, to));
        }
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, item: Ref<IShellItem>, folder: Ref<IShellItem>, name: &PCWSTR) -> windows::core::Result<()> {
        self.aim(item, folder, name);
        Ok(())
    }
    fn PostMoveItem(&self, _: u32, item: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> {
        if hr.is_ok()
            && let Some((from, to)) = path_of(item).zip(path_of(new))
        {
            forget(&from);
            let replaced = self.replaced(&to);
            self.push(Raw::Moved(from, to, replaced));
        }
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, item: Ref<IShellItem>, folder: Ref<IShellItem>, name: &PCWSTR) -> windows::core::Result<()> {
        self.aim(item, folder, name);
        Ok(())
    }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> {
        if hr.is_ok()
            && let Some(to) = path_of(new)
        {
            let replaced = self.replaced(&to);
            self.push(Raw::Copied(to, replaced));
        }
        Ok(())
    }
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> windows::core::Result<()> {
        if self.recycle_only && flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(&self, _: u32, item: Ref<IShellItem>, hr: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> {
        if hr.is_ok()
            && let Some(from) = path_of(item)
        {
            self.push(Raw::Deleted(from, path_of(new)));
        }
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, hr: HRESULT, new: Ref<IShellItem>) -> windows::core::Result<()> {
        if hr.is_ok()
            && let Some(path) = path_of(new)
        {
            self.push(Raw::Created(path));
        }
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
}

/// Tên mới không được trùng mục khác: để Windows hỏi ghi đè khi đổi tên là mời mất file.
fn free(target: &Path, current: Option<&Path>) -> Result<(), SfeError> {
    if exists(target) && !current.is_some_and(|c| same_name(c, target)) {
        return Err(SfeError::new(ErrorCode::Invalid, "Đã có mục tên này."));
    }
    Ok(())
}

fn named(name: &str) -> Vec<u16> {
    name.encode_utf16().chain([0]).collect()
}

/// Xếp các mục của một lệnh vào `op`.
fn queue(fo: &IFileOperation, op: &FileOp) -> Result<(), SfeError> {
    unsafe {
        match op {
            FileOp::Rename { path, name } => {
                check_name(name)?;
                free(&path.with_file_name(name), Some(path))?;
                fo.RenameItem(&item(path)?, PCWSTR(named(name).as_ptr()), None).map_err(win_error)
            }
            FileOp::NewFolder { dir, name } | FileOp::NewFile { dir, name } => {
                check_name(name)?;
                free(&dir.join(name), None)?;
                // FILE_ATTRIBUTE_DIRECTORY hoặc FILE_ATTRIBUTE_NORMAL.
                let attributes = if matches!(op, FileOp::NewFolder { .. }) { 0x10 } else { 0x80 };
                fo.NewItem(&item(dir)?, attributes, PCWSTR(named(name).as_ptr()), PCWSTR::null(), None).map_err(win_error)
            }
            FileOp::Delete { paths } => {
                for path in paths {
                    fo.DeleteItem(&item(path)?, None).map_err(win_error)?;
                }
                Ok(())
            }
            FileOp::Copy { paths, dest, .. } => {
                let dest = item(dest)?;
                for path in paths {
                    fo.CopyItem(&item(path)?, &dest, PCWSTR::null(), None).map_err(win_error)?;
                }
                Ok(())
            }
            FileOp::Move { items } => {
                for one in items {
                    let name = one.name.as_deref().map(named);
                    let name = name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr()));
                    fo.MoveItem(&item(&one.from)?, &item(&one.to_dir)?, name, None).map_err(win_error)?;
                }
                Ok(())
            }
        }
    }
}

/// Chạy một lệnh. `true` nếu người dùng dừng giữa chừng.
fn one(request: &OpRequest, op: &FileOp, sink: &IFileOperationProgressSink) -> Result<bool, SfeError> {
    unsafe {
        let fo: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL).map_err(win_error)?;
        // WANTNUKEWARNING: không vào Thùng rác được thì Windows phải hỏi trước khi xóa hẳn.
        let mut flags = FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING;
        if matches!(op, FileOp::Copy { keep_both: true, .. }) {
            flags |= FOF_RENAMEONCOLLISION;
        }
        if request.silent {
            flags |= FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI;
        }
        fo.SetOperationFlags(flags).map_err(win_error)?;
        if request.owner != 0 {
            fo.SetOwnerWindow(HWND(request.owner as *mut _)).map_err(win_error)?;
        }
        queue(&fo, op)?;
        let cookie = fo.Advise(sink).map_err(win_error)?;
        let performed = fo.PerformOperations();
        let aborted = fo.GetAnyOperationsAborted().is_ok_and(|b| b.as_bool());
        let _ = fo.Unadvise(cookie);
        match performed {
            Err(e) if !aborted => Err(win_error(e)),
            _ => Ok(aborted),
        }
    }
}

fn perform(request: &OpRequest) -> Report {
    let _ = unsafe { OleInitialize(None) };
    let state = Rc::new(RefCell::new(State::default()));
    let sink: IFileOperationProgressSink = Sink { state: state.clone(), recycle_only: request.recycle_only }.into();
    let mut report = Report::default();
    for op in &request.ops {
        match one(request, op, &sink) {
            Ok(false) => continue,
            Ok(true) => report.aborted = true,
            Err(e) => report.error = Some(e),
        }
        break;
    }
    let raw = std::mem::take(&mut state.borrow_mut().done);
    report.done = raw.into_iter().filter_map(stamped).collect();
    report
}

fn stamped(raw: Raw) -> Option<Done> {
    Some(match raw {
        Raw::Renamed(from, to) => Done::Renamed { stamp: stamp(&to).ok()?, from, to },
        Raw::Created(path) => Done::Created { stamp: stamp(&path).ok()?, path },
        Raw::Copied(to, replaced) => Done::Copied { stamp: stamp(&to).ok()?, to, replaced },
        Raw::Moved(from, to, replaced) => Done::Moved { stamp: stamp(&to).ok()?, from, to, replaced },
        Raw::Deleted(from, bin) => Done::Deleted { from, bin },
    })
}
