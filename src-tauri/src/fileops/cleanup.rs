//! Commands that execute an app-proposed list: folder cleanup, duplicate removal, and folder sync.

use std::path::{Path, PathBuf};

use serde::Serialize;
use sfe_core::cleanup;
use sfe_core::clock::now_ms;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::{FileOp, MoveItem};
use sfe_core::path::exact;
use sfe_core::sync::lock;
use tauri::{State, WebviewWindow};

use super::engine::{self, OpSummary, Verb, missing, sentence};
use super::{Files, Operator};
use crate::manage::{Duplicates, PoorPhotos, chosen_copies};
use crate::sessions::{Sessions, refuse_ambiguous};
use crate::support::blocking;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupItem {
    pub(super) name: String,
    /// Target folder to move into, absolute or relative to the folder being cleaned; `None` moves to
    /// the Recycle Bin.
    pub(super) folder: Option<String>,
    pub(super) reason: String,
    pub(super) size: u64,
}

fn suggestions(dir: &Path) -> Result<Vec<CleanupItem>, SfeError> {
    let found = cleanup::suggest(dir, now_ms()).map_err(|e| SfeError::from_io(&e))?;
    Ok(found
        .into_iter()
        .map(|s| CleanupItem {
            name: s.path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            folder: match s.action {
                cleanup::Action::MoveTo(folder) => Some(folder),
                cleanup::Action::Delete => None,
            },
            reason: s.reason,
            size: s.size,
        })
        .collect())
}

/// Execute only the user-selected suggestions. Suggestions are recomputed so nothing outside the
/// list can be triggered; deletions go to the Recycle Bin, and the whole batch undoes with one
/// Ctrl+Z.
pub(super) fn carry_out(operator: &Operator, dir: &Path, found: Vec<CleanupItem>, names: &[String], done: &str) -> Result<OpSummary, SfeError> {
    let (mut moves, mut deletes) = (Vec::new(), Vec::new());
    for item in found.into_iter().filter(|i| names.contains(&i.name)) {
        let from = dir.join(&item.name);
        refuse_ambiguous(std::slice::from_ref(&from))?;
        match item.folder {
            Some(folder) => {
                let to_dir = dir.join(folder);
                std::fs::create_dir_all(exact(&to_dir)).map_err(|e| SfeError::from_io(&e))?;
                moves.push(MoveItem { from, to_dir, name: None });
            }
            None => deletes.push(from),
        }
    }
    let count = moves.len() + deletes.len();
    if count == 0 {
        return Ok(OpSummary::only("Không còn file nào để làm"));
    }
    let mut ops = Vec::new();
    if !moves.is_empty() {
        ops.push(FileOp::Move { items: moves });
    }
    if !deletes.is_empty() {
        ops.push(FileOp::Delete { paths: deletes });
    }
    let mut left = 0;
    let mut summary = engine::execute(&operator.journal, ops.clone(), Verb::Move, None, |request| {
        let report = operator.run(request)?;
        left = missing(&ops, &report.done);
        Ok(report)
    })?;
    summary.message = sentence(&[(left, format!("{left} mục chưa làm được"))], format!("{done} {} mục", count - left as usize));
    Ok(summary)
}

#[tauri::command]
pub async fn cleanup_suggest(sessions: State<'_, Sessions>, session: u32) -> Result<Vec<CleanupItem>, SfeError> {
    let dir = sessions.shell_dir(session)?;
    blocking(move || suggestions(&dir)).await
}

#[tauri::command]
pub async fn cleanup_apply(window: WebviewWindow, files: State<'_, Files>, sessions: State<'_, Sessions>, session: u32, names: Vec<String>) -> Result<OpSummary, SfeError> {
    let dir = sessions.shell_dir(session)?;
    let operator = files.operator(&window);
    blocking(move || carry_out(&operator, &dir, suggestions(&dir)?, &names, "Đã dọn")).await
}

/// Move selected duplicate files to the Recycle Bin.
#[tauri::command]
pub async fn delete_duplicates(window: WebviewWindow, files: State<'_, Files>, duplicates: State<'_, Duplicates>, chosen: Vec<(usize, usize)>) -> Result<OpSummary, SfeError> {
    let paths = chosen_copies(&lock(&duplicates.0), &chosen);
    if paths.is_empty() {
        return Ok(OpSummary::only("Không có gì để xóa"));
    }
    refuse_ambiguous(&paths)?;
    let operator = files.operator(&window);
    blocking(move || operator.execute(vec![FileOp::Delete { paths }], Verb::Delete, None)).await
}

/// Move selected blurry or dark pictures to the Recycle Bin. Unlike duplicates, all may go.
#[tauri::command]
pub async fn delete_poor_photos(window: WebviewWindow, files: State<'_, Files>, found: State<'_, PoorPhotos>, chosen: Vec<usize>) -> Result<OpSummary, SfeError> {
    let paths = found.chosen(&chosen);
    if paths.is_empty() {
        return Ok(OpSummary::only("Không có gì để xóa"));
    }
    refuse_ambiguous(&paths)?;
    let operator = files.operator(&window);
    blocking(move || operator.execute(vec![FileOp::Delete { paths }], Verb::Delete, None)).await
}

/// Copy differing items from `from` to `to`, preserving relative paths. Windows prompts on name
/// collisions.
fn sync_ops(from: &Path, to: &Path, rels: &[String]) -> Result<Vec<FileOp>, SfeError> {
    let mut by_dir = std::collections::BTreeMap::<PathBuf, Vec<PathBuf>>::new();
    for rel in rels {
        let rel = Path::new(rel);
        if rel.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
            return Err(SfeError::new(ErrorCode::Invalid, "Đường dẫn không hợp lệ."));
        }
        let dir = to.join(rel).parent().unwrap_or(to).to_path_buf();
        by_dir.entry(dir).or_default().push(from.join(rel));
    }
    Ok(by_dir.into_iter().map(|(dest, paths)| FileOp::Copy { paths, dest, keep_both: false }).collect())
}

#[tauri::command]
pub async fn sync_folders(window: WebviewWindow, files: State<'_, Files>, sessions: State<'_, Sessions>, from: String, to: String, rels: Vec<String>) -> Result<OpSummary, SfeError> {
    let (from, to) = (sessions.resolve(&from), sessions.resolve(&to));
    let ops = sync_ops(&from, &to, &rels)?;
    if ops.is_empty() {
        return Ok(OpSummary::only("Không có gì để chép"));
    }
    let operator = files.operator(&window);
    blocking(move || operator.execute(ops, Verb::Copy, None)).await
}
