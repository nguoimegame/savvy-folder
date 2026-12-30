//! Preview pane, thumbnails, and item properties.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::extension::{ExtensionStore, Manifest};
use sfe_shell::{Details, Props, ThumbHost};
use tauri::State;

use crate::sessions::Sessions;
use crate::support::blocking;

#[tauri::command]
pub fn viewer_for(store: State<'_, Arc<ExtensionStore>>, ext: String) -> Option<Manifest> {
    store.viewer_for(&ext).cloned()
}

/// Queries the rendering process for an item; `None` if it doesn't exist. Requests queue under
/// load, so wait on a separate thread: blocking the UI command thread stalls all other commands.
async fn look<T: Send + 'static>(
    sessions: &Sessions,
    thumbs: &Arc<ThumbHost>,
    session: u32,
    id: u32,
    work: impl FnOnce(&ThumbHost, &Path) -> Option<T> + Send + 'static,
) -> Result<Option<T>, SfeError> {
    let Ok(path) = sessions.shell_path(session, id) else { return Ok(None) };
    let thumbs = thumbs.clone();
    blocking(move || Ok(work(&thumbs, &path))).await
}

/// Thumbnail or native icon for an item; `None` tells the UI to use the app's fallback icon.
#[tauri::command]
pub async fn thumbnail(
    sessions: State<'_, Sessions>,
    thumbs: State<'_, Arc<ThumbHost>>,
    session: u32,
    id: u32,
    size: u32,
    icon_only: bool,
) -> Result<Option<String>, SfeError> {
    look(&sessions, &thumbs, session, id, move |thumbs, path| thumbs.image(path, size.clamp(16, 256) as i32, icon_only)).await
}

/// Image dimensions and authors.
#[tauri::command]
pub async fn item_details(
    sessions: State<'_, Sessions>,
    thumbs: State<'_, Arc<ThumbHost>>,
    session: u32,
    id: u32,
) -> Result<Option<Details>, SfeError> {
    look(&sessions, &thumbs, session, id, ThumbHost::details).await
}

#[tauri::command]
pub async fn item_props(sessions: State<'_, Sessions>, thumbs: State<'_, Arc<ThumbHost>>, session: u32, id: u32) -> Result<Option<Props>, SfeError> {
    look(&sessions, &thumbs, session, id, ThumbHost::props).await
}

#[tauri::command]
pub async fn set_item_props(sessions: State<'_, Sessions>, thumbs: State<'_, Arc<ThumbHost>>, session: u32, id: u32, props: Props) -> Result<(), SfeError> {
    let path = sessions.shell_path(session, id)?;
    let thumbs = thumbs.inner().clone();
    blocking(move || thumbs.set_props(&path, props)).await
}

#[tauri::command(async)]
pub fn office_text(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<String, SfeError> {
    let path = sessions.shell_path(session, id)?;
    sfe_core::office::text(&path)
}

/// A slice of the selected file for the viewer. Returns raw bytes without JSON encoding.
pub(crate) fn read_at(path: &Path, offset: u64, len: u32) -> Result<Vec<u8>, SfeError> {
    const MAX_READ: u32 = 4 * 1024 * 1024;
    if len > MAX_READ {
        return Err(SfeError::new(ErrorCode::TooLarge, "Đọc quá nhiều trong một lần."));
    }
    let failed = |e: std::io::Error| SfeError::from_io(&e);
    let mut file = File::open(path).map_err(failed)?;
    file.seek(SeekFrom::Start(offset)).map_err(failed)?;
    let mut bytes = Vec::new();
    file.take(len.into()).read_to_end(&mut bytes).map_err(failed)?;
    Ok(bytes)
}

#[tauri::command(async)]
pub fn read_range(
    sessions: State<'_, Sessions>,
    session: u32,
    id: u32,
    offset: u64,
    len: u32,
) -> Result<tauri::ipc::Response, SfeError> {
    let path = sessions.paths(session, &[id])?.remove(0);
    read_at(&path, offset, len).map(tauri::ipc::Response::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_at_returns_a_slice_and_refuses_oversized_requests() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("a.txt");
        std::fs::write(&file, "0123456789").unwrap();
        assert_eq!(read_at(&file, 2, 3).unwrap(), b"234");
        assert_eq!(read_at(&file, 8, 100).unwrap(), b"89");
        assert!(read_at(&file, 50, 10).unwrap().is_empty());
        assert!(read_at(&file, 0, 4 * 1024 * 1024 + 1).is_err());
        assert!(read_at(d.path(), 0, 1).is_err());
    }
}
