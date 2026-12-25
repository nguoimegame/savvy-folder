use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::extension::{ExtensionStore, Manifest};
use sfe_core::listing::{ListEvent, Listing, Page, View};
use sfe_core::settings::{data_dir, load_settings, save_settings};
use sfe_core::theme::{Issue, Theme, load_themes};
use sfe_shell::{MenuOutcome, ShellHost};
use tauri::ipc::Channel;
use tauri::{State, WebviewWindow};

use crate::drag_out;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Default)]
pub struct Sessions {
    next: AtomicU32,
    open: Mutex<HashMap<u32, Arc<Listing>>>,
    /// Đường dẫn có tên không biểu diễn được bằng Unicode: chuỗi hiện ra -> đường dẫn thật.
    exotic: Mutex<HashMap<String, PathBuf>>,
}

impl Sessions {
    pub fn get(&self, session: u32) -> Result<Arc<Listing>, SfeError> {
        lock(&self.open)
            .get(&session)
            .cloned()
            .ok_or_else(|| SfeError::new(ErrorCode::NotFound, "Thư mục này đã đóng."))
    }

    /// Đường dẫn thật của các dòng; giao diện chỉ gửi `id`.
    fn paths(&self, session: u32, ids: &[u32]) -> Result<Vec<PathBuf>, SfeError> {
        let listing = self.get(session)?;
        let paths: Vec<PathBuf> = ids.iter().filter_map(|&id| listing.path_of(id)).collect();
        if paths.is_empty() {
            return Err(SfeError::new(ErrorCode::NotFound, "Không tìm thấy mục này."));
        }
        Ok(paths)
    }

    fn remember(&self, path: PathBuf) -> String {
        match path.to_str() {
            Some(exact) => exact.to_owned(),
            None => {
                let shown = path.to_string_lossy().into_owned();
                lock(&self.exotic).insert(shown.clone(), path);
                shown
            }
        }
    }

    fn resolve(&self, shown: &str) -> PathBuf {
        lock(&self.exotic).get(shown).cloned().unwrap_or_else(|| PathBuf::from(shown))
    }
}

#[tauri::command]
pub fn initial_path() -> String {
    let mut args = std::env::args_os().skip_while(|a| a != "--open").skip(1);
    args.next()
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("C:\\"))
        .to_string_lossy()
        .into_owned()
}

/// Đồng bộ để các lần mở chạy đúng thứ tự; việc đọc nằm ở luồng nền.
#[tauri::command]
pub fn open_dir(sessions: State<'_, Sessions>, path: String, view: View, on_event: Channel<ListEvent>) -> u32 {
    let listing = Listing::open(&sessions.resolve(&path), view, move |event| {
        let _ = on_event.send(event);
    });
    let id = sessions.next.fetch_add(1, Ordering::Relaxed) + 1;
    let mut open = lock(&sessions.open);
    open.values().for_each(|old| old.cancel());
    open.clear();
    open.insert(id, listing);
    id
}

#[tauri::command(async)]
pub fn rows(sessions: State<'_, Sessions>, session: u32, start: u32, len: u32) -> Result<Page, SfeError> {
    Ok(sessions.get(session)?.page(start, len))
}

#[tauri::command(async)]
pub fn set_view(sessions: State<'_, Sessions>, session: u32, view: View) -> Result<u64, SfeError> {
    Ok(sessions.get(session)?.set_view(view))
}

#[tauri::command]
pub fn row_path(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<String, SfeError> {
    let path = sessions
        .get(session)?
        .path_of(id)
        .ok_or_else(|| SfeError::new(ErrorCode::NotFound, "Không tìm thấy mục này."))?;
    Ok(sessions.remember(path))
}

/// Chạy ngoài luồng chính vì menu đứng chờ người dùng.
#[tauri::command(async)]
pub fn show_context_menu(
    sessions: State<'_, Sessions>,
    shell: State<'_, ShellHost>,
    session: u32,
    ids: Vec<u32>,
) -> Result<MenuOutcome, SfeError> {
    shell.show(&sessions.paths(session, &ids)?, None)
}

#[tauri::command(async)]
pub fn start_drag(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
) -> Result<&'static str, SfeError> {
    drag_out::start(window, sessions.paths(session, &ids)?)
}

#[derive(Serialize)]
pub struct ThemeProblem {
    file: String,
    issues: Vec<Issue>,
}

#[derive(Serialize)]
pub struct ThemeList {
    selected: String,
    themes: Vec<Theme>,
    problems: Vec<ThemeProblem>,
}

#[tauri::command(async)]
pub fn themes() -> ThemeList {
    let dir = data_dir();
    let set = load_themes(&dir.join("themes"));
    ThemeList {
        selected: load_settings(&dir).theme,
        themes: set.themes,
        problems: set
            .problems
            .into_iter()
            .map(|(file, issues)| ThemeProblem { file: file.display().to_string(), issues })
            .collect(),
    }
}

#[tauri::command(async)]
pub fn set_theme(id: String) -> Result<(), SfeError> {
    let dir = data_dir();
    let mut settings = load_settings(&dir);
    settings.theme = id;
    save_settings(&dir, &settings)
}

#[tauri::command]
pub fn viewer_for(store: State<'_, Arc<ExtensionStore>>, ext: String) -> Option<Manifest> {
    store.viewer_for(&ext).cloned()
}

#[tauri::command]
pub fn close_dir(sessions: State<'_, Sessions>, session: u32) {
    if let Some(listing) = lock(&sessions.open).remove(&session) {
        listing.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[test]
    fn folder_with_invalid_unicode_name_can_be_reopened() {
        let sessions = Sessions::default();
        let real = PathBuf::from("C:\\x").join(OsString::from_wide(&[0x61, 0xD800]));
        let shown = sessions.remember(real.clone());
        assert_eq!(sessions.resolve(&shown), real);
        assert_eq!(sessions.resolve("C:\\Users"), PathBuf::from("C:\\Users"));
    }
}
