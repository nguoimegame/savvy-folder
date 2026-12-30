//! Home page: Favorites and recently opened files.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use sfe_core::error::SfeError;
use sfe_core::path::exact;
use sfe_core::settings::{data_dir, load_settings, update_settings};
use sfe_shell::ShellHost;
use sfe_shell::paths::link_targets;
use sfe_core::path::same_place;
use tauri::State;

use crate::places::add_pin;
use crate::sessions::{Sessions, refuse_ambiguous};
use crate::support::change_settings;
use crate::window::on_a_drive;

const RECENT: usize = 30;
/// Number of newest shortcuts inspected to find `RECENT` existing files.
const LOOKED_AT: usize = 200;

#[derive(Serialize)]
pub struct File {
    name: String,
    path: String,
    folder: String,
}

#[derive(Serialize)]
pub struct Home {
    favorites: Vec<File>,
    recent: Vec<File>,
}

fn file(sessions: &Sessions, path: PathBuf) -> File {
    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    let folder = path.parent().map(|p| sessions.remember(p.to_path_buf())).unwrap_or_default();
    File { name, folder, path: sessions.remember(path) }
}

/// Shortcuts in the Windows Recent folder, newest first.
fn newest_links(dir: &Path, limit: usize) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut links: Vec<_> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            let is_link = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
            is_link.then(|| Some((entry.metadata().ok()?.modified().ok()?, path)))?
        })
        .collect();
    links.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    links.into_iter().take(limit).map(|(_, path)| path).collect()
}

#[tauri::command(async)]
pub fn home(sessions: State<'_, Sessions>) -> Home {
    let links = std::env::var_os("APPDATA")
        .map(|data| newest_links(&PathBuf::from(data).join(r"Microsoft\Windows\Recent"), LOOKED_AT))
        .unwrap_or_default();
    // Don't probe remote targets: if that host is offline, Home would hang.
    let recent = link_targets(&links, RECENT, |p| on_a_drive(p) && exact(p).is_file());
    Home {
        favorites: load_settings(&data_dir()).favorites.into_iter().map(|p| file(&sessions, p)).collect(),
        recent: recent.into_iter().map(|p| file(&sessions, p)).collect(),
    }
}

#[tauri::command(async)]
pub fn favorite(sessions: State<'_, Sessions>, path: String) -> Result<(), SfeError> {
    let path = sessions.resolve(&path);
    update_settings(&data_dir(), |settings| add_pin(&mut settings.favorites, path)).map(drop)
}

#[tauri::command(async)]
pub fn unfavorite(path: String) -> Result<(), SfeError> {
    change_settings(|settings| settings.favorites.retain(|p| !same_place(p, Path::new(&path))))
}

/// Opens a Home page file with its default application.
#[tauri::command(async)]
pub fn open_path(
    sessions: State<'_, Sessions>,
    shell: State<'_, Arc<ShellHost>>,
    path: String,
) -> Result<(), SfeError> {
    let path = sessions.resolve(&path);
    refuse_ambiguous(std::slice::from_ref(&path))?;
    shell.open(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    #[test]
    fn recent_links_come_newest_first() {
        let d = tempfile::tempdir().unwrap();
        for (name, age) in [("cu.lnk", 100), ("moi.lnk", 1), ("khac.txt", 0)] {
            let file = std::fs::File::create(d.path().join(name)).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(age)).unwrap();
        }
        let names: Vec<_> = newest_links(d.path(), 5).iter().map(|p| p.file_name().unwrap().to_owned()).collect();
        assert_eq!(names, ["moi.lnk", "cu.lnk"]);
        assert_eq!(newest_links(d.path(), 1).len(), 1);
    }
}
