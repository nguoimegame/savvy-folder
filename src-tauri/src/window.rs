//! App window: startup folder, minimize, maximize, close, and opening new windows.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf, Prefix};

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::path::exact;
use tauri::{State, WebviewWindow};

use crate::sessions::Sessions;
use crate::support::app_exe;

/// Path after `--open`. The registry command is `--open "%1"`: for a drive root, the trailing `\"`
/// is parsed as an escaped quote, so `C:\` arrives here as `C:"`.
fn open_argument(args: impl Iterator<Item = OsString>) -> Option<PathBuf> {
    let asked = args.skip_while(|a| a != "--open").nth(1)?;
    match asked.to_str().and_then(|a| a.strip_suffix('"')) {
        Some(root) => Some(PathBuf::from(format!("{root}\\"))),
        None => Some(PathBuf::from(asked)),
    }
}

#[tauri::command]
pub fn initial_path(sessions: State<'_, Sessions>) -> Initial {
    let asked = open_argument(std::env::args_os());
    let explicit = asked.is_some();
    let path = asked
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("C:\\"));
    Initial { path: sessions.remember(path), explicit }
}

#[derive(Serialize)]
pub struct Initial {
    path: String,
    explicit: bool,
}

/// Path on a drive, not a network share written like `\\server\folder`.
pub(crate) fn on_a_drive(path: &Path) -> bool {
    matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}

/// Drive path that is no longer a folder. Network paths are not queried: if the remote host is
/// offline, it hangs for a long time.
fn gone(paths: Vec<String>, resolve: impl Fn(&str) -> PathBuf) -> Vec<String> {
    paths
        .into_iter()
        .filter(|shown| {
            let path = resolve(shown);
            on_a_drive(&path) && !exact(&path).is_dir()
        })
        .collect()
}

#[tauri::command(async)]
pub fn missing_dirs(sessions: State<'_, Sessions>, paths: Vec<String>) -> Vec<String> {
    gone(paths, |shown| sessions.resolve(shown))
}

/// A new window is another instance of the app, so it does not touch this window's session.
#[tauri::command(async)]
pub fn new_window(sessions: State<'_, Sessions>, path: String) -> Result<(), SfeError> {
    std::process::Command::new(app_exe()?)
        .arg("--open")
        .arg(sessions.resolve(&path))
        .spawn()
        .map(drop)
        .map_err(|e| SfeError::from_io(&e))
}

fn window_error(e: tauri::Error) -> SfeError {
    SfeError::new(ErrorCode::Io, e.to_string())
}

/// Closing the last tab closes the window.
#[tauri::command]
pub fn close_window(window: WebviewWindow) -> Result<(), SfeError> {
    window.close().map_err(window_error)
}

#[tauri::command]
pub fn minimize_window(window: WebviewWindow) -> Result<(), SfeError> {
    window.minimize().map_err(window_error)
}

#[tauri::command]
pub fn toggle_maximize(window: WebviewWindow) -> Result<(), SfeError> {
    if window.is_maximized().map_err(window_error)? { window.unmaximize() } else { window.maximize() }.map_err(window_error)
}

#[tauri::command]
pub fn is_maximized(window: WebviewWindow) -> bool {
    window.is_maximized().unwrap_or(false)
}

#[tauri::command]
pub fn toggle_fullscreen(window: WebviewWindow) -> Result<(), SfeError> {
    let full = window.is_fullscreen().map_err(window_error)?;
    window.set_fullscreen(!full).map_err(window_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_root_from_the_registry_command_is_repaired() {
        let asked = |args: &[&str]| open_argument(args.iter().map(OsString::from));
        // `"app.exe" --open "%1"` with `C:\` arrives at the app as `C:"`.
        assert_eq!(asked(&["app", "--open", "C:\""]), Some(PathBuf::from("C:\\")));
        assert_eq!(asked(&["app", "--open", "D:\\a b"]), Some(PathBuf::from("D:\\a b")));
        assert_eq!(asked(&["app"]), None);
    }

    #[test]
    fn only_local_folders_can_be_reported_gone() {
        let d = tempfile::tempdir().unwrap();
        let here = d.path().to_str().unwrap().to_owned();
        let missing = format!("{here}\\không-có");
        let asked = vec![here, missing.clone(), r"\\máy-không-có\chia-sẻ".into()];
        assert_eq!(gone(asked, |s| PathBuf::from(s)), [missing]);
    }
}
