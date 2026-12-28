//! Nhãn màu, mã băm, file trùng và so sánh thư mục.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::settings::{data_dir, load_settings, update_settings};
use tauri::State;

use crate::commands::{Found, FoundFile, Sessions, blocking, lock};

const COLORS: [&str; 6] = ["red", "orange", "yellow", "green", "blue", "purple"];

/// Khóa theo chữ thường: Windows không phân biệt hoa thường trong đường dẫn.
fn key(path: &Path) -> String {
    sfe_core::path::plain(path).to_string_lossy().trim_end_matches('\\').to_lowercase()
}

#[tauri::command(async)]
pub fn labels() -> std::collections::BTreeMap<String, String> {
    load_settings(&data_dir()).labels
}

/// `color` là `None` thì bỏ nhãn.
#[tauri::command]
pub async fn set_labels(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>, color: Option<String>) -> Result<(), SfeError> {
    if color.as_deref().is_some_and(|c| !COLORS.contains(&c)) {
        return Err(SfeError::new(ErrorCode::Invalid, "Không có màu nhãn này."));
    }
    let paths = sessions.shell_paths(session, &ids)?;
    blocking(move || {
        update_settings(&data_dir(), |settings| {
            for path in &paths {
                match &color {
                    Some(color) => settings.labels.insert(key(path), color.clone()),
                    None => settings.labels.remove(&key(path)),
                };
            }
            Ok(())
        })
        .map(drop)
    })
    .await
}

/// `c:\...` thành `C:\...`.
fn drive_upper(path: &str) -> String {
    let mut chars: Vec<char> = path.chars().collect();
    if chars.get(1) == Some(&':') {
        chars[0] = chars[0].to_ascii_uppercase();
    }
    chars.into_iter().collect()
}

/// Các mục có nhãn nằm trong `path` (kể cả thư mục con), mục đã mất thì bỏ qua.
fn labelled_in(labels: &std::collections::BTreeMap<String, String>, path: &Path, color: Option<&str>) -> Vec<FoundFile> {
    let below = format!("{}\\", key(path));
    labels
        .iter()
        .filter(|(at, has)| at.starts_with(&below) && color.is_none_or(|c| c == has.as_str()))
        .filter_map(|(at, _)| {
            let at = PathBuf::from(at);
            // Khóa đã bị viết thường; lấy lại tên đúng như trên đĩa.
            let at = sfe_core::path::long(&at).map(|p| sfe_core::path::plain(&p)).unwrap_or(at);
            let meta = std::fs::metadata(&at).ok()?;
            let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
            Some(FoundFile {
                name: at.file_name()?.to_string_lossy().into_owned(),
                folder: drive_upper(&at.parent()?.to_string_lossy()),
                size: if meta.is_dir() { 0 } else { meta.len() },
                modified_ms: modified.map_or(0, |d| d.as_millis() as i64),
                is_folder: meta.is_dir(),
            })
        })
        .collect()
}

#[tauri::command]
pub async fn labelled(sessions: State<'_, Sessions>, path: String, color: Option<String>) -> Result<Found, SfeError> {
    let root = sessions.resolve(&path);
    blocking(move || Ok(Found { files: labelled_in(&load_settings(&data_dir()).labels, &root, color.as_deref()), complete: true })).await
}

#[derive(Serialize)]
pub struct Hashes {
    md5: String,
    sha256: String,
}

#[tauri::command]
pub async fn file_hashes(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<Hashes, SfeError> {
    let path = sessions.shell_paths(session, &[id])?.remove(0);
    blocking(move || {
        let (md5, sha256) = sfe_core::hashes::hashes(&path).map_err(|e| SfeError::from_io(&e))?;
        Ok(Hashes { md5, sha256 })
    })
    .await
}

/// Lần tìm trùng gần nhất: lệnh xóa chỉ được chỉ vào những file này.
#[derive(Default)]
pub struct Duplicates(pub(crate) Mutex<Vec<Vec<PathBuf>>>);

#[derive(Serialize)]
pub struct DuplicateGroup {
    size: u64,
    files: Vec<String>,
}

#[derive(Serialize)]
pub struct DuplicateFound {
    groups: Vec<DuplicateGroup>,
    complete: bool,
}

#[tauri::command]
pub async fn find_duplicates(sessions: State<'_, Sessions>, duplicates: State<'_, Duplicates>, path: String) -> Result<DuplicateFound, SfeError> {
    let root = sessions.resolve(&path);
    let found = blocking({
        let root = root.clone();
        move || Ok(sfe_core::duplicates::find(&root, &AtomicBool::new(false)))
    })
    .await?;
    *lock(&duplicates.0) = found.groups.iter().map(|g| g.files.iter().map(|f| f.path.clone()).collect()).collect();
    let shown = |p: &Path| p.strip_prefix(&root).unwrap_or(p).to_string_lossy().into_owned();
    Ok(DuplicateFound {
        groups: found.groups.iter().map(|g| DuplicateGroup { size: g.size, files: g.files.iter().map(|f| shown(&f.path)).collect() }).collect(),
        complete: found.complete,
    })
}

/// Các file được chọn để xóa. Nhóm nào bị chọn hết thì bản đầu được giữ lại.
pub(crate) fn chosen_copies(groups: &[Vec<PathBuf>], chosen: &[(usize, usize)]) -> Vec<PathBuf> {
    groups
        .iter()
        .enumerate()
        .flat_map(|(g, files)| {
            let mut picked: Vec<usize> = (0..files.len()).filter(|&f| chosen.contains(&(g, f))).collect();
            if picked.len() == files.len() {
                picked.remove(0);
            }
            picked.into_iter().map(move |f| files[f].clone())
        })
        .collect()
}

#[tauri::command]
pub async fn compare_folders(sessions: State<'_, Sessions>, left: String, right: String) -> Result<Comparison, SfeError> {
    let (left, right) = (sessions.resolve(&left), sessions.resolve(&right));
    blocking(move || {
        let found = sfe_core::compare::compare(&left, &right, &AtomicBool::new(false)).map_err(|e| SfeError::from_io(&e))?;
        Ok(Comparison { diffs: found.diffs, complete: found.complete })
    })
    .await
}

#[derive(Serialize)]
pub struct Comparison {
    diffs: Vec<sfe_core::compare::Diff>,
    complete: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_listed_below_a_folder_and_by_color() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Bao Cao.txt");
        std::fs::write(&file, "x").unwrap();
        let labels = [(key(&file), "red".to_string()), (key(&dir.path().join("mat.txt")), "red".to_string())].into();
        assert_eq!(labelled_in(&labels, dir.path(), None).len(), 1);
        assert_eq!(labelled_in(&labels, dir.path(), Some("red"))[0].name, "Bao Cao.txt");
        assert!(labelled_in(&labels, dir.path(), Some("blue")).is_empty());
        assert_eq!(drive_upper("c:\\a"), "C:\\a");
    }

    #[test]
    fn one_copy_of_every_group_is_always_kept() {
        let groups = vec![vec![PathBuf::from("a"), PathBuf::from("b")], vec![PathBuf::from("c"), PathBuf::from("d")]];
        let chosen = chosen_copies(&groups, &[(0, 0), (0, 1), (1, 1), (9, 9)]);
        assert_eq!(chosen, [PathBuf::from("b"), PathBuf::from("d")]);
    }
}
