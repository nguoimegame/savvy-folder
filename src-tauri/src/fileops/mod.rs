//! File operation commands: resolve `id` to paths, run in the helper process, log for undo.
//! This file handles delete, undo, clipboard, and paste; submodules hold other command groups.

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
use crate::support::{Working, blocking};
use crate::zips;

/// Shared operation log and helper process location.
pub struct Files {
    exe: PathBuf,
    journal: Arc<Mutex<Journal>>,
    /// Undo runs sequentially: the next call can only inspect state after the previous finishes.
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

/// Run operations on behalf of a window: Windows dialogs are parented to it, and completed work
/// goes into the shared log. Safe to send across threads.
struct Operator {
    exe: PathBuf,
    owner: isize,
    journal: Arc<Mutex<Journal>>,
    undoing: Arc<Mutex<()>>,
}

impl Operator {
    /// Run in the helper process without logging.
    fn run(&self, request: &OpRequest) -> Result<Report, SfeError> {
        let _working = Working::start();
        run_op(&self.exe, &OpRequest { ops: request.ops.clone(), owner: self.owner, ..*request })
    }

    /// Like `run`, and records where files were moved. Undo bypasses this so it never learns backward.
    fn run_learning(&self, request: &OpRequest) -> Result<Report, SfeError> {
        let report = self.run(request)?;
        // When moving a whole folder, Windows also reports each inner file: those were not user choices.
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

    /// `dest`: folder whose newly created items will be selected.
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

/// Delete permanently. The UI has already confirmed with the user.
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

/// Whether `dest` is one of `paths` or inside one of them.
fn inside(dest: &Path, paths: &[PathBuf]) -> bool {
    let dest = key(dest);
    paths.iter().any(|path| {
        let path = key(path);
        dest == path || dest.strip_prefix(&path).is_some_and(|rest| rest.starts_with('\\'))
    })
}

/// Several folders that frequently receive files of the same type as the selected items.
#[tauri::command]
pub async fn move_targets(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<Vec<String>, SfeError> {
    let (Ok(here), Ok(paths)) = (sessions.shell_dir(session), sessions.shell_paths(session, &ids)) else { return Ok(Vec::new()) };
    let found = blocking(move || {
        // A folder cannot move into itself. Sampling the first few hundred items is enough to infer file
        // types without stalling on a full-drive selection.
        let chosen: Vec<PathBuf> = paths.into_iter().take(200).collect();
        let (folders, files): (Vec<PathBuf>, Vec<PathBuf>) = chosen.into_iter().partition(|p| p.is_dir());
        let mut found = destinations::suggest(&data_dir(), &files, &here, now_ms());
        found.retain(|dest| !inside(dest, &folders));
        Ok(found)
    })
    .await?;
    Ok(found.into_iter().map(|folder| sessions.remember(folder)).collect())
}

/// Move items into `dest`, like cut and paste.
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
        // These names belong to the destination folder, not the current view: do not select them here.
        summary.names.clear();
        source.refresh(&ids);
        Ok(summary)
    })
    .await
}

/// Current folder, used to re-select items inside it. Search results are not a folder, so nothing
/// is selected there.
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

/// Items in the current folder that have been Cut, so they can be dimmed.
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
        // Also covers rewriting the ZIP after its items have been pasted.
        let _working = Working::start();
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
            // Once moved, items cannot be pasted a second time; errors here are not worth reporting.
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

/// Paste into a selected folder (the Windows context menu's Paste command).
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

/// Paste into a folder by path: a Space map tile, or the folder being searched.
#[tauri::command]
pub async fn file_paste_at(window: WebviewWindow, files: State<'_, Files>, path: PathBuf) -> Result<OpSummary, SfeError> {
    let dest = plain(&path);
    refuse_ambiguous(std::slice::from_ref(&dest))?;
    paste_into(&files, &window, dest).await
}
