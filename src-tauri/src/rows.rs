//! Các dòng của bảng file: mở thư mục, đọc từng trang, đổi cách xem, kéo đi.

use std::sync::Arc;

use sfe_core::error::SfeError;
use sfe_core::listing::{ListEvent, Page, Properties, View};
use sfe_shell::ThumbHost;
use tauri::ipc::Channel;
use tauri::{State, WebviewWindow};

use crate::drag_out;
use crate::sessions::{Sessions, not_found};
use crate::space::Spaces;
use crate::support::blocking;

/// Đồng bộ để các lần mở chạy đúng thứ tự; việc đọc nằm ở luồng nền.
#[tauri::command]
pub fn open_dir(sessions: State<'_, Sessions>, path: String, view: View, on_event: Channel<ListEvent>, pane: Option<u32>) -> u32 {
    sessions.open_folder(pane.unwrap_or(0), &sessions.resolve(&path), view, move |event| {
        let _ = on_event.send(event);
    })
}

#[tauri::command]
pub fn close_dir(sessions: State<'_, Sessions>, spaces: State<'_, Arc<Spaces>>, session: u32) {
    sessions.close(&spaces, session);
}

#[tauri::command(async)]
pub fn rows(sessions: State<'_, Sessions>, session: u32, start: u32, len: u32) -> Result<Page, SfeError> {
    Ok(sessions.get(session)?.page(start, len))
}

#[tauri::command(async)]
pub fn set_view(sessions: State<'_, Sessions>, thumbs: State<'_, Arc<ThumbHost>>, session: u32, view: View) -> Result<u64, SfeError> {
    let listing = sessions.folder(session)?;
    if view.key.is_property() {
        // Mỗi file một lần hỏi host, nên thư mục nhiều file thì lâu.
        listing.add_properties(listing.missing_properties().into_iter().map(|(name, at, path)| {
            let read = thumbs.details(&path).unwrap_or_default();
            (name, at, Properties { dimensions: read.dimensions, author: read.author })
        }));
    }
    Ok(listing.set_view(view))
}

#[tauri::command]
pub fn row_path(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<String, SfeError> {
    let path = sessions.get(session)?.path_of(id).ok_or_else(not_found)?;
    Ok(sessions.remember(path))
}

#[tauri::command(async)]
pub fn find_prefix(sessions: State<'_, Sessions>, session: u32, prefix: String, from: u32) -> Result<Option<u32>, SfeError> {
    Ok(sessions.folder(session)?.find_prefix(&prefix, from))
}

/// Tổng dung lượng một thư mục của danh sách; `None` khi phiên đã đóng hay đang ở trong ZIP.
#[tauri::command]
pub async fn folder_size(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<Option<u64>, SfeError> {
    let listing = sessions.folder(session)?;
    if listing.archive().is_some() {
        return Ok(None);
    }
    let Some(path) = listing.path_of(id) else { return Ok(None) };
    blocking(move || Ok(sfe_core::foldersize::folder_size(&path, || listing.is_cancelled()))).await
}

#[tauri::command(async)]
pub fn size_of(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<Option<u64>, SfeError> {
    Ok(sessions.folder(session)?.size_of(&ids))
}

#[tauri::command(async)]
pub fn find_ids(sessions: State<'_, Sessions>, session: u32, names: Vec<String>) -> Result<Vec<u32>, SfeError> {
    Ok(sessions.get(session)?.ids_of(&names))
}

#[tauri::command(async)]
pub fn ids_in(sessions: State<'_, Sessions>, session: u32, start: u32, end: u32) -> Result<Vec<u32>, SfeError> {
    Ok(sessions.get(session)?.ids_in(start, end))
}

#[tauri::command(async)]
pub fn visible_ids(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<Vec<u32>, SfeError> {
    Ok(sessions.get(session)?.visible(&ids))
}

#[tauri::command(async)]
pub fn names_of(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<Vec<String>, SfeError> {
    Ok(sessions.get(session)?.names_of(&ids))
}

#[tauri::command(async)]
pub fn start_drag(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
) -> Result<&'static str, SfeError> {
    drag_out::start(window, sessions.real_paths(session, &ids)?)
}
