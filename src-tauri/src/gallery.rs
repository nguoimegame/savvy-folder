//! Trang Gallery: mọi ảnh trong thư mục Ảnh.

use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use sfe_shell::ThumbHost;
use tauri::{AppHandle, Manager, State};

/// Nhiều hơn thì chỉ giữ những ảnh mới nhất.
const LIMIT: usize = 2000;
const KINDS: [&str; 8] = ["jpg", "jpeg", "png", "gif", "bmp", "webp", "heic", "tif"];
const HIDDEN: u32 = 0x2;
const REPARSE: u32 = 0x400;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    name: String,
    folder: String,
    modified_ms: i64,
}

/// Ảnh dưới `root`, mới nhất trước. Không đi theo liên kết, bỏ mục ẩn.
fn photos(root: &Path, limit: usize) -> Vec<Photo> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(inside) = std::fs::read_dir(&folder) else { continue };
        for entry in inside.filter_map(Result::ok) {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.file_attributes() & HIDDEN != 0 || meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                if meta.file_attributes() & REPARSE == 0 {
                    folders.push(entry.path());
                }
                continue;
            }
            let path = entry.path();
            if !path.extension().is_some_and(|e| KINDS.iter().any(|k| e.eq_ignore_ascii_case(k))) {
                continue;
            }
            let (Some(name), Some(folder)) = (path.file_name().and_then(|n| n.to_str()), folder.to_str()) else { continue };
            let modified_ms = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
            found.push(Photo { name: name.into(), folder: folder.into(), modified_ms });
        }
    }
    found.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then_with(|| a.name.cmp(&b.name)));
    found.truncate(limit);
    found
}

/// Chỉ vẽ ảnh nằm trong thư mục Ảnh, để webview không đọc được file bất kỳ.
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

#[tauri::command(async)]
pub fn photo_thumb(app: AppHandle, thumbs: State<'_, Arc<ThumbHost>>, path: PathBuf) -> Option<String> {
    let root = pictures(&app)?;
    if !inside(&root, &path) {
        return None;
    }
    thumbs.image(&path, 256, false)
}

#[cfg(test)]
mod tests {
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
