//! View, restore, and empty the Recycle Bin.

use std::path::{Path, PathBuf};

use sfe_core::error::SfeError;
use sfe_core::fileop::{Done, FileOp, MoveItem, free_name};
use sfe_core::path::exact;
use sfe_core::recycle::{self, Trashed};
use sfe_shell::OpRequest;
use tauri::{State, WebviewWindow};

use super::Files;
use super::engine::OpSummary;
use crate::support::blocking;

#[tauri::command(async)]
pub fn bin_list() -> Vec<Trashed> {
    recycle::list()
}

/// Restore items to their original location; rename if a name collision exists.
fn restore_ops(items: &[Trashed], ids: &[String]) -> Result<Vec<MoveItem>, SfeError> {
    let mut taken = Vec::new();
    items
        .iter()
        .filter(|item| ids.contains(&item.id))
        .map(|item| {
            let to_dir = PathBuf::from(&item.from);
            std::fs::create_dir_all(exact(&to_dir)).map_err(|e| SfeError::from_io(&e))?;
            let name = Path::new(&item.name);
            let (base, ext) = match name.extension().filter(|_| !item.folder) {
                Some(ext) => (name.file_stem().unwrap_or_default(), format!(".{}", ext.to_string_lossy())),
                None => (name.as_os_str(), String::new()),
            };
            let base = base.to_string_lossy();
            // Two items with the same name restored to the same folder in one batch must not overwrite each
            // other.
            let mut free = free_name(&to_dir, &base, &ext);
            let mut n = 1;
            while taken.contains(&to_dir.join(&free).to_string_lossy().to_lowercase()) {
                n += 1;
                free = free_name(&to_dir, &format!("{base} - {n}"), &ext);
            }
            taken.push(to_dir.join(&free).to_string_lossy().to_lowercase());
            Ok(MoveItem { from: PathBuf::from(&item.id), to_dir, name: Some(free) })
        })
        .collect()
}

#[tauri::command]
pub async fn bin_restore(window: WebviewWindow, files: State<'_, Files>, ids: Vec<String>) -> Result<OpSummary, SfeError> {
    let operator = files.operator(&window);
    blocking(move || {
        let items = restore_ops(&recycle::list(), &ids)?;
        if items.is_empty() {
            return Ok(OpSummary::only("Không còn gì để khôi phục"));
        }
        let count = items.len();
        let report = operator.run(&OpRequest { ops: vec![FileOp::Move { items }], owner: 0, recycle_only: true, silent: false })?;
        let restored = report.done.iter().filter(|d| matches!(d, Done::Moved { .. })).count();
        Ok(match report.error {
            Some(error) => OpSummary::only(&format!("Khôi phục gặp lỗi: {}", error.message)),
            None => OpSummary::only(&format!("Đã khôi phục {restored}/{count} mục")),
        })
    })
    .await
}

/// Empty the Recycle Bin. The UI has already confirmed with the user.
#[tauri::command]
pub async fn bin_empty() -> Result<(), SfeError> {
    blocking(|| sfe_shell::empty_recycle_bin(None)).await
}
