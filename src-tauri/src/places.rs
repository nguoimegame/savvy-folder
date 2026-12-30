//! Sidebar: known folders, pinned items, and drives.

use std::path::{Path, PathBuf};

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::path::same_place;
use sfe_core::places::Drive;
use sfe_core::settings::{data_dir, load_settings, update_settings};
use tauri::{AppHandle, Manager, State};

use crate::sessions::Sessions;
use crate::support::change_settings;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub kind: &'static str,
    pub name: String,
    pub path: String,
}

#[derive(Serialize)]
pub struct Pinned {
    pub name: String,
    pub path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Places {
    pub folders: Vec<Folder>,
    pub pinned: Vec<Pinned>,
    pub drives: Vec<Drive>,
    pub wsl: Vec<Pinned>,
}

/// Linux distros for the sidebar; Docker's two internal distros are hidden from the user.
fn wsl(distros: Vec<String>) -> Vec<Pinned> {
    distros
        .into_iter()
        .filter(|name| !name.starts_with("docker-desktop"))
        .map(|name| Pinned { path: format!(r"\\wsl.localhost\{name}"), name })
        .collect()
}

#[tauri::command(async)]
pub fn places(app: AppHandle) -> Places {
    let resolver = app.path();
    let known = [
        ("downloads", "Tải xuống", resolver.download_dir()),
        ("documents", "Tài liệu", resolver.document_dir()),
        ("desktop", "Màn hình nền", resolver.desktop_dir()),
        ("pictures", "Ảnh", resolver.picture_dir()),
        ("music", "Nhạc", resolver.audio_dir()),
        ("videos", "Video", resolver.video_dir()),
        ("onedrive", "OneDrive", std::env::var_os("OneDrive").map(PathBuf::from).ok_or(tauri::Error::UnknownPath)),
        ("cloud", "Dropbox", resolver.home_dir().map(|home| home.join("Dropbox"))),
        ("cloud", "Google Drive", resolver.home_dir().map(|home| home.join("Google Drive"))),
        ("cloud", "iCloud Drive", resolver.home_dir().map(|home| home.join("iCloudDrive"))),
        ("home", "Thư mục người dùng", resolver.home_dir()),
    ];
    let folders = known
        .into_iter()
        .filter_map(|(kind, name, found)| {
            let path = found.ok().filter(|p| p.is_dir())?;
            Some(Folder { kind, name: name.into(), path: path.to_string_lossy().into_owned() })
        })
        .collect();
    let pinned = load_settings(&data_dir())
        .pins
        .into_iter()
        .map(|path| {
            let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
            Pinned { name, path: path.to_string_lossy().into_owned() }
        })
        .collect();
    Places { folders, pinned, drives: sfe_core::places::drives(), wsl: wsl(sfe_shell::paths::wsl_distros()) }
}

pub(crate) fn add_pin(pins: &mut Vec<PathBuf>, path: PathBuf) -> Result<(), SfeError> {
    // Non-Unicode names cannot be written to settings.json.
    if path.to_str().is_none() || !path.is_absolute() {
        return Err(SfeError::new(ErrorCode::Unsupported, "Không lưu được đường dẫn này."));
    }
    if !pins.iter().any(|p| same_place(p, &path)) {
        pins.push(path);
    }
    Ok(())
}

#[tauri::command(async)]
pub fn pin(sessions: State<'_, Sessions>, path: String) -> Result<(), SfeError> {
    let path = sessions.resolve(&path);
    update_settings(&data_dir(), |settings| add_pin(&mut settings.pins, path)).map(drop)
}

/// Moves pinned item `path` to the position of `before`.
pub(crate) fn move_pin_to(pins: &mut Vec<PathBuf>, path: &Path, before: &Path) {
    let find = |pins: &[PathBuf], path: &Path| pins.iter().position(|p| same_place(p, path));
    let (Some(from), Some(to)) = (find(pins, path), find(pins, before)) else { return };
    let moved = pins.remove(from);
    pins.insert(to, moved);
}

#[tauri::command(async)]
pub fn move_pin(path: String, before: String) -> Result<(), SfeError> {
    change_settings(|settings| move_pin_to(&mut settings.pins, Path::new(&path), Path::new(&before)))
}

#[tauri::command(async)]
pub fn unpin(path: String) -> Result<(), SfeError> {
    change_settings(|settings| settings.pins.retain(|p| !same_place(p, Path::new(&path))))
}

/// Accepts drive roots only (`C:\`).
pub(crate) fn drive_root(path: &str) -> Result<PathBuf, SfeError> {
    match path.as_bytes() {
        [letter, b':', b'\\'] if letter.is_ascii_alphabetic() => Ok(PathBuf::from(path)),
        _ => Err(SfeError::new(ErrorCode::Invalid, "Đây không phải ổ đĩa.")),
    }
}

#[tauri::command(async)]
pub fn drive_rename(path: String, label: String) -> Result<(), SfeError> {
    sfe_core::places::set_label(&drive_root(&path)?, &label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docker_distributions_are_not_listed() {
        let listed = wsl(vec!["docker-desktop".into(), "Ubuntu".into(), "docker-desktop-data".into()]);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].path, r"\\wsl.localhost\Ubuntu");
    }

    #[test]
    fn pins_move_to_where_they_are_dropped() {
        let mut pins: Vec<PathBuf> = ["C:\\a", "C:\\b", "C:\\c"].map(PathBuf::from).into();
        move_pin_to(&mut pins, Path::new("C:\\c"), Path::new("C:\\a"));
        assert_eq!(pins, ["C:\\c", "C:\\a", "C:\\b"].map(PathBuf::from));
        move_pin_to(&mut pins, Path::new("C:\\c"), Path::new("C:\\b"));
        assert_eq!(pins, ["C:\\a", "C:\\b", "C:\\c"].map(PathBuf::from));
        move_pin_to(&mut pins, Path::new("C:\\x"), Path::new("C:\\b"));
        assert_eq!(pins.len(), 3);
    }

    #[test]
    fn pins_are_absolute_and_listed_once() {
        let mut pins = Vec::new();
        add_pin(&mut pins, "C:\\A".into()).unwrap();
        add_pin(&mut pins, "c:\\a\\".into()).unwrap();
        assert!(add_pin(&mut pins, "tương đối".into()).is_err());
        assert_eq!(pins, [PathBuf::from("C:\\A")]);
    }
}
