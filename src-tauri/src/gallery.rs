//! Gallery page: all images in the Pictures folder.

use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use sfe_core::attributes::{is_hidden, is_link};
use sfe_core::clock::modified_ms;
use sfe_core::error::SfeError;
use sfe_shell::ThumbHost;
use tauri::{AppHandle, Manager, State};

use crate::support::blocking;

/// Above this limit, keep only the newest images.
const LIMIT: usize = 2000;
const KINDS: [&str; 8] = ["jpg", "jpeg", "png", "gif", "bmp", "webp", "heic", "tif"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    name: String,
    folder: String,
    modified_ms: i64,
}

/// Images under `root`, newest first. Does not follow links and skips hidden items.
fn photos(root: &Path, limit: usize) -> Vec<Photo> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(inside) = std::fs::read_dir(&folder) else { continue };
        for entry in inside.filter_map(Result::ok) {
            let Ok(meta) = entry.metadata() else { continue };
            if is_hidden(meta.file_attributes()) || is_link(&meta) {
                continue;
            }
            if meta.is_dir() {
                folders.push(entry.path());
                continue;
            }
            let path = entry.path();
            if !path.extension().is_some_and(|e| KINDS.iter().any(|k| e.eq_ignore_ascii_case(k))) {
                continue;
            }
            let (Some(name), Some(folder)) = (path.file_name().and_then(|n| n.to_str()), folder.to_str()) else { continue };
            found.push(Photo { name: name.into(), folder: folder.into(), modified_ms: modified_ms(&meta) });
        }
    }
    found.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then_with(|| a.name.cmp(&b.name)));
    found.truncate(limit);
    found
}

/// Only renders images inside the Pictures folder so the webview cannot read arbitrary files.
fn inside(root: &Path, path: &Path) -> bool {
    path.starts_with(root) && !path.components().any(|c| c == Component::ParentDir)
}

fn pictures(app: &AppHandle) -> Option<PathBuf> {
    app.path().picture_dir().ok()
}

#[tauri::command(async)]
pub fn gallery(app: AppHandle) -> Vec<Photo> {
    pictures(&app).map_or_else(Vec::new, |root| photos(&root, LIMIT))
}

/// This page requests a batch of images at once, so wait on a separate thread.
#[tauri::command]
pub async fn photo_thumb(app: AppHandle, thumbs: State<'_, Arc<ThumbHost>>, path: PathBuf) -> Result<Option<String>, SfeError> {
    if !pictures(&app).is_some_and(|root| inside(&root, &path)) {
        return Ok(None);
    }
    let thumbs = thumbs.inner().clone();
    blocking(move || Ok(thumbs.image(&path, 256, false))).await
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use super::*;

    #[test]
    fn lists_pictures_newest_first_and_stays_inside() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("sau")).unwrap();
        for (i, name) in ["cu.jpg", "sau/moi.PNG", "bo.txt"].iter().enumerate() {
            let file = std::fs::File::create(d.path().join(name)).unwrap();
            file.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1000 + i as u64)).unwrap();
        }
        let names: Vec<String> = photos(d.path(), 10).into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["moi.PNG", "cu.jpg"]);
        assert_eq!(photos(d.path(), 1).len(), 1);
        assert!(inside(d.path(), &d.path().join("sau").join("moi.PNG")));
        assert!(!inside(d.path(), &d.path().join("..").join("x.jpg")));
        assert!(!inside(d.path(), Path::new(r"C:\Windows\x.jpg")));
    }
}
