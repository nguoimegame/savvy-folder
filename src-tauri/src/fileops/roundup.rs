//! Roundup for the open folder and removal of files the user selects from it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use sfe_core::clock::now_ms;
use sfe_core::error::SfeError;
use sfe_core::path::same_place;
use sfe_core::roundup::{self, Item};
use sfe_core::sync::lock;
use sfe_shell::paths::installed_programs;
use tauri::{State, WebviewWindow};

use super::cleanup::{CleanupItem, carry_out};
use super::engine::{OpSummary, sentence};
use super::Files;
use crate::sessions::Sessions;
use crate::support::blocking;

/// Most recent roundup: delete commands may only target these files.
#[derive(Default)]
struct Seen {
    order: u64,
    dir: PathBuf,
    items: Vec<Item>,
}

impl Seen {
    /// Ignore a late older scan: the user is selecting from the newer result.
    fn keep(&mut self, newer: Seen) {
        if newer.order > self.order {
            *self = newer;
        }
    }
}

#[derive(Default)]
pub struct Roundup(Arc<Mutex<Seen>>, AtomicU64);

#[tauri::command]
pub async fn roundup_look(sessions: State<'_, Sessions>, last: State<'_, Roundup>, session: u32) -> Result<Vec<Item>, SfeError> {
    let dir = sessions.shell_dir(session)?;
    let order = last.1.fetch_add(1, SeqCst) + 1;
    let last = last.0.clone();
    blocking(move || {
        let found = roundup::look(&dir, now_ms(), &installed_programs()).map_err(|e| SfeError::from_io(&e))?;
        lock(&last).keep(Seen { order, dir, items: found.clone() });
        Ok(found)
    })
    .await
}

/// Moves selected files to the Recycle Bin. Files modified since the scan are skipped and reported.
#[tauri::command]
pub async fn roundup_apply(window: WebviewWindow, files: State<'_, Files>, sessions: State<'_, Sessions>, last: State<'_, Roundup>, session: u32, names: Vec<String>) -> Result<OpSummary, SfeError> {
    let dir = sessions.shell_dir(session)?;
    let operator = files.operator(&window);
    let last = last.0.clone();
    blocking(move || {
        let found: Vec<CleanupItem> = {
            let held = lock(&last);
            let mine = if same_place(&held.dir, &dir) { held.items.as_slice() } else { &[] };
            mine.iter()
                .filter(|item| names.contains(&item.name) && roundup::unchanged(&dir, item))
                .map(|item| CleanupItem { name: item.name.clone(), folder: None, reason: String::new(), size: item.size })
                .collect()
        };
        let skipped = names.len().saturating_sub(found.len()) as u32;
        let mut summary = carry_out(&operator, &dir, found, &names, "Đã dọn")?;
        summary.message = sentence(&[(skipped, format!("{skipped} file đã đổi từ lúc xem nên để yên"))], summary.message);
        Ok(summary)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_older_look_does_not_replace_the_newer_one() {
        let seen = |order, dir: &str| Seen { order, dir: dir.into(), items: Vec::new() };
        let mut last = Seen::default();
        last.keep(seen(2, r"C:\b"));
        last.keep(seen(1, r"C:\a"));
        assert_eq!(last.dir, PathBuf::from(r"C:\b"));
        last.keep(seen(3, r"C:\c"));
        assert_eq!(last.dir, PathBuf::from(r"C:\c"));
    }
}
