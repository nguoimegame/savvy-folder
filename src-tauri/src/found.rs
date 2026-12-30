//! Results list for searches outside a search session: Windows Search, color labels, images, and
//! semantic search.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use sfe_core::clock::modified_ms;
use sfe_core::error::SfeError;
use sfe_core::path::exact;
use sfe_shell::{FindRequest, wide};
use tauri::State;

use crate::sessions::Sessions;
use crate::support::{blocking, host_exe};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundFile {
    pub(crate) name: String,
    /// Parent folder.
    pub(crate) folder: String,
    pub(crate) size: u64,
    pub(crate) modified_ms: i64,
    pub(crate) is_folder: bool,
}

impl FoundFile {
    /// `None` if the item is no longer on disk.
    pub(crate) fn read(path: &Path) -> Option<Self> {
        let meta = std::fs::metadata(exact(path)).ok()?;
        Some(Self {
            name: path.file_name()?.to_string_lossy().into_owned(),
            folder: path.parent()?.to_string_lossy().into_owned(),
            size: if meta.is_dir() { 0 } else { meta.len() },
            modified_ms: modified_ms(&meta),
            is_folder: meta.is_dir(),
        })
    }
}

#[derive(Serialize)]
pub struct Found {
    pub(crate) files: Vec<FoundFile>,
    /// `false`: timed out; results may be incomplete.
    pub(crate) complete: bool,
}

/// Searches via Windows Search: inside file contents, by properties, or across the entire PC.
#[tauri::command]
pub async fn find_windows(sessions: State<'_, Sessions>, query: String, path: Option<String>) -> Result<Found, SfeError> {
    let scope = path.map(|p| wide::encode(&sessions.resolve(&p)));
    let request = FindRequest { query: sfe_shell::aqs(&query), scope, limit: 500 };
    let exe = host_exe()?;
    blocking(move || {
        let (paths, complete) = sfe_shell::find(&exe, &request, Duration::from_secs(45))?;
        Ok(Found { files: paths.iter().filter_map(|path| FoundFile::read(path)).collect(), complete })
    })
    .await
}
