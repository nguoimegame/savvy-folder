//! Lệnh thao tác file: đổi `id` ra đường dẫn, chạy trong tiến trình phụ, ghi nhật ký để hoàn tác.
//! File này có xóa, hoàn tác, clipboard và dán; mỗi file con là một nhóm lệnh khác.

pub mod bin;
pub mod cleanup;
pub mod create;
pub mod drop;
mod engine;
pub mod rename;
pub mod roundup;
pub mod rules;
pub mod zip;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sfe_core::archive::remove as remove_from_zip;
use sfe_core::clipboard;
use sfe_core::clock::now_ms;
use sfe_core::destinations;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::{Done, FileOp, Journal, Report};
use sfe_core::path::{key, plain};
use sfe_core::settings::data_dir;
use sfe_shell::{OpRequest, run_op};
use tauri::{State, WebviewWindow};

pub(crate) use engine::record_copies;
use engine::{OpSummary, Verb, same_path};

use crate::sessions::{Sessions, refuse_ambiguous};
use crate::space::Spaces;
use crate::support::blocking;
use crate::zips;

/// Nhật ký dùng chung và chỗ của tiến trình phụ.
pub struct Files {
    exe: PathBuf,
    journal: Arc<Mutex<Journal>>,
    /// Hoàn tác chạy lần lượt: lệnh sau chỉ xét được khi lệnh trước đã làm xong.
    undoing: Arc<Mutex<()>>,
}

impl Files {
    pub fn new(exe: PathBuf) -> Self {
        Self { exe, journal: Arc::default(), undoing: Arc::default() }
    }

    pub(crate) fn journal(&self) -> Arc<Mutex<Journal>> {
        self.journal.clone()
    }

    fn operator(&self, window: &WebviewWindow) -> Operator {
        Operator {
            exe: self.exe.clone(),
            owner: window.hwnd().map_or(0, |h| h.0 as isize),
            journal: self.journal.clone(),
            undoing: self.undoing.clone(),
        }
    }
}

/// Chạy lệnh thay cho một cửa sổ: hộp thoại của Windows lấy cửa sổ ấy làm chủ, việc đã xong vào
/// nhật ký chung. Mang được sang luồng khác.
struct Operator {
    exe: PathBuf,
    owner: isize,
    journal: Arc<Mutex<Journal>>,
    undoing: Arc<Mutex<()>>,
}

impl Operator {
    /// Chạy trong tiến trình phụ, không ghi nhật ký.
    fn run(&self, request: &OpRequest) -> Result<Report, SfeError> {
        run_op(&self.exe, &OpRequest { ops: request.ops.clone(), owner: self.owner, ..*request })
    }

    /// Như `run`, và nhớ các file được chuyển đi đâu. Hoàn tác không qua đây, nên không học ngược.
    fn run_learning(&self, request: &OpRequest) -> Result<Report, SfeError> {
        let report = self.run(request)?;
        // Chuyển cả thư mục thì Windows còn báo từng file bên trong: đó không phải lựa chọn của người dùng.
        let folders: Vec<&PathBuf> = report
            .done
            .iter()
            .filter_map(|done| match done {
                Done::Moved { to, stamp, .. } if stamp.dir => Some(to),
                _ => None,
            })
            .collect();
        let moved: Vec<(PathBuf, PathBuf)> = report
            .done
            .iter()
            .filter_map(|done| match done {
                Done::Moved { from, to, stamp, .. } if !stamp.dir && !folders.iter().any(|folder| to.starts_with(folder)) => Some((plain(from), plain(to))),
                _ => None,
            })
            .collect();
        destinations::record(&data_dir(), &moved, now_ms());
        Ok(report)
    }

    /// `dest`: thư mục mà các mục mới trong đó sẽ được chọn.
    fn execute(&self, ops: Vec<FileOp>, verb: Verb, dest: Option<&Path>) -> Result<OpSummary, SfeError> {
        engine::execute(&self.journal, ops, verb, dest, |request| self.run_learning(request))
    }

    fn undo(&self, view: Option<&Path>) -> Result<OpSummary, SfeError> {
        engine::undo_last(&self.journal, &self.undoing, view, |request| self.run(request))
    }

    fn redo(&self, view: Option<&Path>) -> Result<OpSummary, SfeError> {
        engine::redo_last(&self.journal, &self.undoing, view, |request| self.run(request))
    }

    fn paste(&self, held: Option<(Vec<PathBuf>, bool)>, dest: &Path) -> Result<(OpSummary, bool), SfeError> {
        engine::paste(&self.journal, held, dest, |request| self.run_learning(request))
    }
}

async fn remove(
    window: &WebviewWindow,
    files: &Files,
    sessions: &Sessions,
    session: u32,
    ids: Vec<u32>,
    op: impl FnOnce(Vec<PathBuf>) -> FileOp,
) -> Result<OpSummary, SfeError> {
    let ops = vec![op(sessions.shell_paths(session, &ids)?)];
    let source = sessions.get(session)?;
    let operator = files.operator(window);
    blocking(move || {
        let summary = operator.execute(ops, Verb::Delete, None)?;
        source.refresh(&ids);
        Ok(summary)
    })
    .await
}

#[tauri::command]
pub async fn file_delete(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
) -> Result<OpSummary, SfeError> {
    remove(&window, &files, &sessions, session, ids, |paths| FileOp::Delete { paths }).await
}

/// Xóa vĩnh viễn. Giao diện đã hỏi người dùng.
#[tauri::command]
pub async fn file_destroy(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
) -> Result<OpSummary, SfeError> {
    remove(&window, &files, &sessions, session, ids, |paths| FileOp::Destroy { paths }).await
}

#[tauri::command]
pub async fn space_delete(
    window: WebviewWindow,
    files: State<'_, Files>,
    spaces: State<'_, Arc<Spaces>>,
    session: u32,
    id: u32,
) -> Result<OpSummary, SfeError> {
    let spaces = spaces.inner().clone();
    let operator = files.operator(&window);
    blocking(move || {
        let (space, path) = spaces.target(session, id)?;
        let summary = operator.execute(vec![FileOp::Delete { paths: vec![path] }], Verb::Delete, None)?;
        space.refresh(id);
        Ok(summary)
    })
    .await
}

/// `dest` là một trong `paths` hoặc nằm trong đó.
fn inside(dest: &Path, paths: &[PathBuf]) -> bool {
    let dest = key(dest);
    paths.iter().any(|path| {
        let path = key(path);
        dest == path || dest.strip_prefix(&path).is_some_and(|rest| rest.starts_with('\\'))
    })
}

/// Vài thư mục hay nhận những file cùng loại với các mục đang chọn.
#[tauri::command]
pub async fn move_targets(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<Vec<String>, SfeError> {
    let (Ok(here), Ok(paths)) = (sessions.shell_dir(session), sessions.shell_paths(session, &ids)) else { return Ok(Vec::new()) };
    let found = blocking(move || {
        // Thư mục không được chuyển vào chính nó. Vài trăm mục đầu đủ để biết loại file, chọn cả ổ cũng không chờ.
        let chosen: Vec<PathBuf> = paths.into_iter().take(200).collect();
        let (folders, files): (Vec<PathBuf>, Vec<PathBuf>) = chosen.into_iter().partition(|p| p.is_dir());
        let mut found = destinations::suggest(&data_dir(), &files, &here, now_ms());
        found.retain(|dest| !inside(dest, &folders));
        Ok(found)
    })
    .await?;
    Ok(found.into_iter().map(|folder| sessions.remember(folder)).collect())
}

/// Chuyển các mục vào `dest`, như cắt rồi dán.
#[tauri::command]
pub async fn move_to(window: WebviewWindow, files: State<'_, Files>, sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>, dest: String) -> Result<OpSummary, SfeError> {
    let paths = sessions.shell_paths(session, &ids)?;
    let dest = plain(&sessions.resolve(&dest));
    refuse_ambiguous(std::slice::from_ref(&dest))?;
    let source = sessions.get(session)?;
    let operator = files.operator(&window);
    blocking(move || {
        if !dest.is_dir() {
            return Err(SfeError::new(ErrorCode::NotFound, "Không còn thư mục đích."));
        }
        if inside(&dest, &paths) {
            return Err(SfeError::new(ErrorCode::Invalid, "Không chuyển được thư mục vào chính nó."));
        }
        let mut summary = operator.paste(Some((paths, true)), &dest)?.0;
        // Tên này nằm ở thư mục đích, không phải thư mục đang xem: đừng chọn lại theo chúng.
        summary.names.clear();
        source.refresh(&ids);
        Ok(summary)
    })
    .await
}

/// Thư mục đang xem, để chọn lại các mục trong đó. Kết quả tìm kiếm không phải một thư mục: khi đó
/// không chọn lại gì.
fn view_of(sessions: &Sessions, session: u32) -> Option<PathBuf> {
    sessions.folder(session).ok().map(|folder| plain(folder.dir()))
}

#[tauri::command]
pub async fn file_undo(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
) -> Result<OpSummary, SfeError> {
    let (view, operator) = (view_of(&sessions, session), files.operator(&window));
    blocking(move || operator.undo(view.as_deref())).await
}

#[tauri::command]
pub async fn file_redo(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
) -> Result<OpSummary, SfeError> {
    let (view, operator) = (view_of(&sessions, session), files.operator(&window));
    blocking(move || operator.redo(view.as_deref())).await
}

#[tauri::command(async)]
pub fn file_clipboard(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>, cut: bool) -> Result<(), SfeError> {
    let zipped = sessions.zip_of(session).filter(|_| cut);
    let paths: Vec<PathBuf> = sessions.real_paths(session, &ids)?.iter().map(|p| plain(p)).collect();
    clipboard::write(&paths, cut)?;
    if let Some((archive, inner)) = zipped {
        let names = paths.iter().filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned())).collect();
        zips::remember_cut(archive, inner, names, paths);
    }
    Ok(())
}

#[tauri::command(async)]
pub fn space_clipboard(spaces: State<'_, Arc<Spaces>>, session: u32, id: u32, cut: bool) -> Result<(), SfeError> {
    let (_, path) = spaces.target(session, id)?;
    clipboard::write(&[plain(&path)], cut)
}

/// Các mục của thư mục đang mở đã được Cắt, để làm mờ.
#[tauri::command(async)]
pub fn cut_ids(sessions: State<'_, Sessions>, session: u32) -> Result<Vec<u32>, SfeError> {
    let listing = sessions.folder(session)?;
    let dir = plain(listing.dir());
    let names: Vec<String> = clipboard::read()
        .filter(|(_, cut)| *cut)
        .map(|(paths, _)| paths)
        .unwrap_or_default()
        .iter()
        .filter(|p| p.parent().is_some_and(|parent| same_path(parent, &dir)))
        .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
        .collect();
    Ok(if names.is_empty() { Vec::new() } else { listing.ids_of(&names) })
}

async fn paste_into(files: &Files, window: &WebviewWindow, dest: PathBuf) -> Result<OpSummary, SfeError> {
    let operator = files.operator(window);
    blocking(move || {
        let held = clipboard::read();
        let seen = clipboard::sequence();
        if let Some((paths, true)) = &held
            && let Some(cut) = zips::take_cut(paths)
        {
            let (mut summary, arrived) = engine::paste_out(cut.staged.clone(), &dest, |request| operator.run(request))?;
            if !arrived {
                summary.message = format!("{} · Các mục vẫn còn trong file ZIP", summary.message);
                return Ok(summary);
            }
            remove_from_zip(&cut.archive, &cut.inner, &cut.names)?;
            let _ = clipboard::clear_if(seen);
            return Ok(summary);
        }
        let (summary, clear) = operator.paste(held, &dest)?;
        if clear {
            // Đã dời xong thì không dán lần hai được; lỗi ở đây không đáng báo.
            let _ = clipboard::clear_if(seen);
        }
        Ok(summary)
    })
    .await
}

#[tauri::command]
pub async fn file_paste(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
) -> Result<OpSummary, SfeError> {
    if let Some((archive, inner)) = sessions.zip_of(session) {
        let Some((paths, _)) = clipboard::read() else { return Ok(OpSummary::only("")) };
        return zip::add_to_zip(archive, inner, paths).await;
    }
    let dest = sessions.shell_dir(session)?;
    paste_into(&files, &window, dest).await
}

/// Dán vào một thư mục đang chọn (lệnh Paste của menu Windows).
#[tauri::command]
pub async fn file_paste_into(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    id: u32,
) -> Result<OpSummary, SfeError> {
    let dest = plain(&sessions.shell_path(session, id)?);
    if !dest.is_dir() {
        return Err(SfeError::new(ErrorCode::Invalid, "Đây không phải thư mục."));
    }
    paste_into(&files, &window, dest).await
}

/// Dán vào một thư mục theo đường dẫn: ô của Bản đồ, hay thư mục đang tìm.
#[tauri::command]
pub async fn file_paste_at(window: WebviewWindow, files: State<'_, Files>, path: PathBuf) -> Result<OpSummary, SfeError> {
    let dest = plain(&path);
    refuse_ambiguous(std::slice::from_ref(&dest))?;
    paste_into(&files, &window, dest).await
}
