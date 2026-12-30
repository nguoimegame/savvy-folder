//! Rename a single item, multiple items using one base name, or each item to its own name.

use std::sync::Arc;

use serde::Serialize;
use sfe_core::clock::modified_ms;
use sfe_core::error::SfeError;
use sfe_core::fileop::{FileOp, plan_rename_list, plan_rename_many};
use sfe_core::path::{exact, plain};
use tauri::{State, WebviewWindow};

use super::Files;
use super::engine::{OpSummary, Verb};
use crate::sessions::Sessions;
use crate::space::Spaces;
use crate::support::blocking;

#[tauri::command]
pub async fn file_rename(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    id: u32,
    name: String,
) -> Result<OpSummary, SfeError> {
    let path = sessions.shell_path(session, id)?;
    let source = sessions.get(session)?;
    let operator = files.operator(&window);
    blocking(move || {
        let dir = path.parent().map(plain);
        let summary = operator.execute(vec![FileOp::Rename { path, name }], Verb::Rename, dir.as_deref())?;
        source.refresh(&[id]);
        Ok(summary)
    })
    .await
}

/// Renames multiple items using one base name; `first` is the item being edited.
#[tauri::command]
pub async fn file_rename_many(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
    first: u32,
    name: String,
) -> Result<OpSummary, SfeError> {
    let ids = sessions.folder(session)?.in_order(&ids);
    let paths = sessions.shell_paths(session, &ids)?;
    let edited = sessions.shell_path(session, first)?;
    let dir = sessions.shell_dir(session)?;
    // If the edited file's extension is typed too, don't make it part of the shared base name.
    let base = edited
        .extension()
        .and_then(|ext| name.strip_suffix(&format!(".{}", ext.to_string_lossy())))
        .unwrap_or(&name)
        .to_string();
    let operator = files.operator(&window);
    blocking(move || operator.execute(plan_rename_many(&paths, &base), Verb::Rename, Some(&dir))).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameItem {
    id: u32,
    name: String,
    folder: bool,
    modified_ms: i64,
}

/// Items to be renamed, in display order.
#[tauri::command(async)]
pub fn rename_items(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<Vec<RenameItem>, SfeError> {
    let ids = sessions.folder(session)?.in_order(&ids);
    ids.into_iter()
        .map(|id| {
            let path = sessions.shell_path(session, id)?;
            let meta = std::fs::symlink_metadata(exact(&path)).map_err(|e| SfeError::from_io(&e))?;
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            Ok(RenameItem { id, name, folder: meta.is_dir(), modified_ms: modified_ms(&meta) })
        })
        .collect()
}

/// Renames each item to the name at the same index in `names`; one undo reverts all of them.
#[tauri::command]
pub async fn file_rename_list(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
    names: Vec<String>,
) -> Result<OpSummary, SfeError> {
    let paths = ids.iter().map(|&id| sessions.shell_path(session, id)).collect::<Result<Vec<_>, _>>()?;
    let dir = sessions.shell_dir(session)?;
    let operator = files.operator(&window);
    blocking(move || operator.execute(plan_rename_list(&paths, &names)?, Verb::Rename, Some(&dir))).await
}

#[tauri::command]
pub async fn space_rename(
    window: WebviewWindow,
    files: State<'_, Files>,
    spaces: State<'_, Arc<Spaces>>,
    session: u32,
    id: u32,
    name: String,
) -> Result<OpSummary, SfeError> {
    let spaces = spaces.inner().clone();
    let operator = files.operator(&window);
    blocking(move || {
        let (space, path) = spaces.target(session, id)?;
        let summary = operator.execute(vec![FileOp::Rename { path, name }], Verb::Rename, None)?;
        space.refresh(id);
        Ok(summary)
    })
    .await
}
