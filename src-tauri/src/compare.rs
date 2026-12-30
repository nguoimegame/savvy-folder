//! Compare two files or two folders. The comparison page is an extension; it names items only by
//! side and relative path, and `CompareHost` in the UI checks those against what was listed.

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sfe_core::attributes::is_cloud_only_at;
use sfe_core::compare::{Diff, Options, compare};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::extension::{ExtensionStore, Manifest};
use sfe_core::path::exact;
use sfe_core::sync::lock;
use tauri::State;

use crate::preview::read_at;
use crate::sessions::Sessions;
use crate::support::blocking;

/// Stops the running comparison: only the latest one matters.
#[derive(Default)]
pub struct Comparing(Mutex<Arc<AtomicBool>>);

impl Comparing {
    fn stop(&self) -> Arc<AtomicBool> {
        let mut running = lock(&self.0);
        running.store(true, Ordering::Relaxed);
        *running = Arc::default();
        running.clone()
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compared {
    name: String,
    is_folder: bool,
    size: u64,
}

#[derive(Serialize)]
pub struct Comparison {
    diffs: Vec<Diff>,
    complete: bool,
}

/// Extension used for comparing; `None` if there is none.
#[tauri::command]
pub fn comparer(store: State<'_, Arc<ExtensionStore>>) -> Option<Manifest> {
    store.comparer().cloned()
}

fn pair(left: &Path, right: &Path) -> Result<[Compared; 2], SfeError> {
    let look = |path: &Path| {
        let meta = std::fs::metadata(exact(path)).map_err(|e| SfeError::from_io(&e))?;
        if meta.is_file() && is_cloud_only_at(path) {
            return Err(SfeError::new(ErrorCode::CloudOnly, "File này chỉ có trên đám mây. Hãy tải về máy trước."));
        }
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        Ok(Compared { name, is_folder: meta.is_dir(), size: if meta.is_dir() { 0 } else { meta.len() } })
    };
    let (left, right) = (look(left)?, look(right)?);
    if left.is_folder != right.is_folder {
        return Err(SfeError::new(ErrorCode::Invalid, "Chỉ so được hai file hoặc hai thư mục."));
    }
    Ok([left, right])
}

/// Names and sizes of the two items; fails unless both are files or both are folders.
#[tauri::command]
pub async fn compare_pair(sessions: State<'_, Sessions>, left: String, right: String) -> Result<[Compared; 2], SfeError> {
    let (left, right) = (sessions.resolve(&left), sessions.resolve(&right));
    blocking(move || pair(&left, &right)).await
}

/// Every item of two folders. `content` compares bytes instead of trusting modification times.
#[tauri::command]
pub async fn compare_folders(sessions: State<'_, Sessions>, comparing: State<'_, Comparing>, left: String, right: String, content: bool) -> Result<Comparison, SfeError> {
    let (left, right) = (sessions.resolve(&left), sessions.resolve(&right));
    let stop = comparing.stop();
    blocking(move || {
        let found = compare(&left, &right, Options { same: true, content }, &stop).map_err(|e| SfeError::from_io(&e))?;
        Ok(Comparison { diffs: found.diffs, complete: found.complete })
    })
    .await
}

#[tauri::command]
pub fn compare_stop(comparing: State<'_, Comparing>) {
    comparing.stop();
}

/// `root` itself when `rel` is empty, otherwise an item below it.
fn inside(root: PathBuf, rel: &str) -> Result<PathBuf, SfeError> {
    if rel.is_empty() {
        return Ok(root);
    }
    if Path::new(rel).components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(SfeError::new(ErrorCode::Invalid, "Đường dẫn không hợp lệ."));
    }
    Ok(root.join(rel))
}

/// A slice of one compared file, as raw bytes.
#[tauri::command]
pub async fn read_compared(sessions: State<'_, Sessions>, root: String, rel: String, offset: u64, len: u32) -> Result<tauri::ipc::Response, SfeError> {
    let path = inside(sessions.resolve(&root), &rel)?;
    blocking(move || {
        if is_cloud_only_at(&path) {
            return Err(SfeError::new(ErrorCode::CloudOnly, "File này chỉ có trên đám mây. Hãy tải về máy trước."));
        }
        read_at(&exact(&path), offset, len).map(tauri::ipc::Response::new)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pair_must_be_of_the_same_kind() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "abc").unwrap();
        let [left, _] = pair(&file, &file).unwrap();
        assert_eq!(left, Compared { name: "a.txt".into(), is_folder: false, size: 3 });
        assert!(pair(dir.path(), dir.path()).unwrap()[0].is_folder);
        assert_eq!(pair(&file, dir.path()).unwrap_err().code, ErrorCode::Invalid);
        assert_eq!(pair(&file, &dir.path().join("khong-co")).unwrap_err().code, ErrorCode::NotFound);
    }

    #[test]
    fn relative_paths_cannot_leave_the_folder() {
        let root = PathBuf::from(r"C:\x");
        assert_eq!(inside(root.clone(), "").unwrap(), root);
        assert_eq!(inside(root.clone(), r"a\b.txt").unwrap(), PathBuf::from(r"C:\x\a\b.txt"));
        for rel in [r"..\b", r"a\..\..\b", r"D:\b", r"\b", "D:b"] {
            assert!(inside(root.clone(), rel).is_err(), "{rel}");
        }
    }

    #[test]
    fn a_new_comparison_stops_the_previous_one() {
        let comparing = Comparing::default();
        let first = comparing.stop();
        let second = comparing.stop();
        assert!(first.load(Ordering::Relaxed) && !second.load(Ordering::Relaxed));
    }
}
