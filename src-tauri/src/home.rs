//! Home page: Favorites and recently opened files.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sfe_core::clock::modified_ms;
use sfe_core::error::SfeError;
use sfe_core::path::{exact, is_ambiguous, same_place};
use sfe_core::settings::{data_dir, load_settings, update_settings};
use sfe_core::sync::lock;
use sfe_shell::paths::{link_targets, links_to};
use sfe_shell::{ShellHost, ThumbHost};
use tauri::State;

use crate::places::add_pin;
use crate::sessions::{Sessions, refuse_ambiguous};
use crate::support::{blocking, change_settings};
use crate::window::on_a_drive;

const RECENT: usize = 60;
/// Number of newest shortcuts inspected to find `RECENT` existing files.
const LOOKED_AT: usize = 200;

/// Files the Home page has listed: the only ones it may draw thumbnails for.
#[derive(Default)]
pub struct Listed(Mutex<HashSet<PathBuf>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct File {
    name: String,
    path: String,
    folder: String,
    /// When it was last opened; `None` for Favorites.
    opened_ms: Option<i64>,
}

#[derive(Serialize)]
pub struct Home {
    favorites: Vec<File>,
    recent: Vec<File>,
}

fn file(sessions: &Sessions, path: PathBuf, opened_ms: Option<i64>) -> File {
    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    let folder = path.parent().map(|p| sessions.remember(p.to_path_buf())).unwrap_or_default();
    File { name, folder, path: sessions.remember(path), opened_ms }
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

/// Windows' own list of recently opened items: one shortcut per item.
fn recent_links(limit: usize) -> Vec<PathBuf> {
    std::env::var_os("APPDATA")
        .map(|data| newest_links(&PathBuf::from(data).join(r"Microsoft\Windows\Recent"), limit))
        .unwrap_or_default()
}

#[tauri::command(async)]
pub fn home(sessions: State<'_, Sessions>, listed: State<'_, Listed>) -> Home {
    let links = recent_links(LOOKED_AT);
    // Don't probe remote targets: if that host is offline, Home would hang.
    let recent = link_targets(&links, RECENT, |p| on_a_drive(p) && exact(p).is_file());
    let favorites = load_settings(&data_dir()).favorites;
    lock(&listed.0).extend(favorites.iter().chain(recent.iter().map(|(_, path)| path)).cloned());
    // Windows rewrites the shortcut each time the file is opened.
    let opened = |link: &Path| std::fs::metadata(link).ok().map(|meta| modified_ms(&meta));
    Home {
        favorites: favorites.into_iter().map(|p| file(&sessions, p, None)).collect(),
        recent: recent.into_iter().map(|(link, p)| file(&sessions, p, opened(&link))).collect(),
    }
}

/// Thumbnail or type icon for a file on the Home page.
#[tauri::command]
pub async fn home_thumb(
    sessions: State<'_, Sessions>,
    listed: State<'_, Listed>,
    thumbs: State<'_, Arc<ThumbHost>>,
    path: String,
    size: u32,
    icon_only: bool,
) -> Result<Option<String>, SfeError> {
    let path = sessions.resolve(&path);
    // Like `home`, don't probe remote files: an offline host would hold a rendering slot.
    if !lock(&listed.0).contains(&path) || !on_a_drive(&path) || is_ambiguous(&path) {
        return Ok(None);
    }
    let thumbs = thumbs.inner().clone();
    blocking(move || Ok(thumbs.image(&path, size.clamp(16, 256) as i32, icon_only))).await
}

/// Deletes the shortcuts among `links` that point to `target`. The file itself is untouched.
fn forget(links: &[PathBuf], target: &Path) -> Result<(), SfeError> {
    links_to(links, target).iter().try_for_each(|link| std::fs::remove_file(link)).map_err(|e| SfeError::from_io(&e))
}

/// Removes a file from Windows' recent list, as File Explorer's "Remove from Recent" does.
#[tauri::command(async)]
pub fn forget_recent(sessions: State<'_, Sessions>, path: String) -> Result<(), SfeError> {
    forget(&recent_links(usize::MAX), &sessions.resolve(&path))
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

    #[test]
    fn forgetting_deletes_only_the_shortcuts_to_that_file() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().canonicalize().unwrap();
        let root = PathBuf::from(root.to_str().unwrap().trim_start_matches(r"\\?\"));
        let [keep, gone] = ["giu.txt", "bo.txt"].map(|name| root.join(name));
        for file in [&keep, &gone] {
            std::fs::write(file, "x").unwrap();
        }
        for (link, target) in [("1.lnk", &keep), ("2.lnk", &gone), ("3.lnk", &gone)] {
            sfe_shell::paths::create_shortcut(target, &root.join(link)).unwrap();
        }
        forget(&newest_links(&root, usize::MAX), &gone).unwrap();
        assert_eq!(newest_links(&root, usize::MAX), [root.join("1.lnk")]);
        assert!(keep.exists() && gone.exists());
    }
}
