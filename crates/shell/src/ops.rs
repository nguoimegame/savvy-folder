//! Runs Windows `IFileOperation` in a helper process and records what it reports as completed.

use std::cell::RefCell;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::{Done, FileOp, Report, check_name, outermost, stamp, stamp_moved};
use sfe_core::path::{exact, is_ambiguous, plain};
use sfe_shell::OpRequest;
use sfe_shell::wide::encode_shell;
use windows::Win32::Foundation::{E_ABORT, HWND};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::UI::Shell::*;
use windows::core::{HRESULT, PCWSTR, Ref, implement};

use crate::stdio;

pub fn run() {
    let report = stdio::request().map_or_else(failed, |request| perform(&request));
    // If the app already closed, nobody is listening; the command still finished.
    let _ = stdio::reply(&report);
}

fn failed(error: SfeError) -> Report {
    Report { error: Some(error), ..Report::default() }
}

fn win_error(e: windows::core::Error) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Windows không làm được: {}", e.message()))
}

/// Finished op without a stamp yet: folders may still be getting populated until the whole command
/// finishes.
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
    /// Pre-existing destination targeted by the upcoming operation.
    existing: Option<PathBuf>,
    /// Just blocked a deletion because it could not go to the Recycle Bin.
    refused: bool,
}

fn wide(path: &Path) -> Vec<u16> {
    encode_shell(&plain(path))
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

/// Moving an item out of the Recycle Bin leaves its `$I` metadata file behind.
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
    /// Remembers the destination if it already exists, so we know whether the subsequent op overwrote
    /// or merged into it.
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
            self.state.borrow_mut().refused = true;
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

/// New name must not collide with another item: letting Windows prompt to overwrite on rename
/// invites losing files.
fn free(target: &Path, current: Option<&Path>) -> Result<(), SfeError> {
    if exists(target) && !current.is_some_and(|c| same_name(c, target)) {
        return Err(SfeError::new(ErrorCode::Invalid, "Đã có mục tên này."));
    }
    Ok(())
}

fn named(name: &str) -> Vec<u16> {
    name.encode_utf16().chain([0]).collect()
}

/// Destination folder for the result. Names Windows misparses would route files to another folder,
/// so they are rejected.
fn folder(dir: &Path) -> Result<IShellItem, SfeError> {
    if is_ambiguous(dir) {
        return Err(SfeError::new(ErrorCode::Unsupported, "Thư mục đích có tên Windows dễ nhầm sang thư mục khác."));
    }
    item(dir)
}

/// Queues the items of a command into `fo`, returning the count queued. `undoing`: undoing an op,
/// so skip individual items that cannot be reverted and recreate missing original folders.
fn queue(fo: &IFileOperation, op: &FileOp, undoing: bool) -> Result<usize, SfeError> {
    unsafe {
        match op {
            FileOp::Rename { path, name } => {
                check_name(name)?;
                free(&path.with_file_name(name), Some(path))?;
                fo.RenameItem(&item(path)?, PCWSTR(named(name).as_ptr()), None).map_err(win_error)?;
                Ok(1)
            }
            FileOp::NewFolder { dir, name } | FileOp::NewFile { dir, name } => {
                check_name(name)?;
                let parent = folder(dir)?;
                free(&dir.join(name), None)?;
                // FILE_ATTRIBUTE_DIRECTORY or FILE_ATTRIBUTE_NORMAL.
                let attributes = if matches!(op, FileOp::NewFolder { .. }) { 0x10 } else { 0x80 };
                fo.NewItem(&parent, attributes, PCWSTR(named(name).as_ptr()), PCWSTR::null(), None).map_err(win_error)?;
                Ok(1)
            }
            FileOp::Delete { paths } | FileOp::Destroy { paths } => {
                let paths = outermost(paths);
                for path in &paths {
                    fo.DeleteItem(&item(path)?, None).map_err(win_error)?;
                }
                Ok(paths.len())
            }
            FileOp::Copy { paths, dest, .. } => {
                let dest = folder(dest)?;
                let paths = outermost(paths);
                for path in &paths {
                    fo.CopyItem(&item(path)?, &dest, PCWSTR::null(), None).map_err(win_error)?;
                }
                Ok(paths.len())
            }
            FileOp::Template { from, dir, name } => {
                check_name(name)?;
                let parent = folder(dir)?;
                free(&dir.join(name), None)?;
                fo.CopyItem(&item(from)?, &parent, PCWSTR(named(name).as_ptr()), None).map_err(win_error)?;
                Ok(1)
            }
            FileOp::Move { items } => {
                let kept = outermost(&items.iter().map(|i| i.from.clone()).collect::<Vec<_>>());
                let mut queued = 0;
                for one in items.iter().filter(|i| kept.contains(&i.from)) {
                    let name = one.name.as_deref().map(named);
                    let name = name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr()));
                    let pair = || {
                        let from = item(&one.from)?;
                        if undoing && !is_ambiguous(&one.to_dir) {
                            std::fs::create_dir_all(exact(&one.to_dir)).map_err(|e| SfeError::from_io(&e))?;
                        }
                        Ok::<_, SfeError>((from, folder(&one.to_dir)?))
                    };
                    match pair() {
                        Ok((from, to)) => fo.MoveItem(&from, &to, name, None).map_err(win_error)?,
                        Err(_) if undoing => continue,
                        Err(e) => return Err(e),
                    }
                    queued += 1;
                }
                Ok(queued)
            }
        }
    }
}

/// Runs a command. Returns `true` if the user stopped midway.
fn one(request: &OpRequest, op: &FileOp, sink: &IFileOperationProgressSink) -> Result<bool, SfeError> {
    unsafe {
        let fo: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL).map_err(win_error)?;
        // WANTNUKEWARNING: if an item cannot go to the Recycle Bin, Windows must prompt before permanent
        // deletion.
        let mut flags = FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING;
        // The app already asked the user before sending a permanent delete command.
        if matches!(op, FileOp::Destroy { .. }) {
            flags = FOF_NOCONFIRMATION;
        }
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
        if queue(&fo, op, request.recycle_only)? == 0 {
            return Ok(false);
        }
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
    // When undoing, run each delete separately: blocking one item makes Windows abort the whole batch.
    let ops: Vec<FileOp> = request
        .ops
        .iter()
        .flat_map(|op| match op {
            FileOp::Delete { paths } if request.recycle_only => {
                outermost(paths).into_iter().map(|p| FileOp::Delete { paths: vec![p] }).collect()
            }
            op => vec![op.clone()],
        })
        .collect();
    for op in &ops {
        let result = one(request, op, &sink);
        // Blocked items simply remain undone; the app counts them from what is missing in `done`.
        if std::mem::take(&mut state.borrow_mut().refused) {
            continue;
        }
        match result {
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
        Raw::Renamed(from, to) => Done::Renamed { stamp: stamp_moved(&to).ok()?, from, to },
        Raw::Created(path) => Done::Created { stamp: stamp(&path).ok()?, path },
        Raw::Copied(to, replaced) => Done::Copied { stamp: stamp(&to).ok()?, to, replaced },
        Raw::Moved(from, to, replaced) => Done::Moved { stamp: stamp_moved(&to).ok()?, from, to, replaced },
        Raw::Deleted(from, bin) => Done::Deleted { from, bin },
    })
}
