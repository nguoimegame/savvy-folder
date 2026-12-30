//! Background index: pre-reads images, PDFs, and documents in selected folders while the PC is
//! idle.

use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::path::same_place;
use sfe_core::settings::{IndexSettings, data_dir, load_settings, update_settings};
use sfe_core::sync::lock;

use crate::smart::{self, Cache, OCR_CACHE, PICTURES, TEXTS, WALKED};
use crate::support::host_exe;

/// Small batches so indexing stops immediately when the user returns.
const BATCH: usize = 25;
const PATIENCE: Duration = Duration::from_secs(30);
/// Wait for this much mouse/keyboard idle time before reading.
const IDLE_MS: u32 = 60_000;
/// Once everything is read, recheck only infrequently.
const REST: Duration = Duration::from_secs(300);

/// Count of read files out of readable files, as of the last scan.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    images: usize,
    images_total: usize,
    documents: usize,
    documents_total: usize,
}

static PROGRESS: Mutex<Progress> = Mutex::new(Progress { images: 0, images_total: 0, documents: 0, documents_total: 0 });

#[repr(C)]
struct LastInput {
    size: u32,
    tick: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetLastInputInfo(info: *mut LastInput) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetTickCount() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn CreateMutexW(attributes: *const std::ffi::c_void, owned: i32, name: *const u16) -> isize;
    fn CloseHandle(handle: isize) -> i32;
    fn GetLastError() -> u32;
}

const ERROR_ALREADY_EXISTS: u32 = 183;

const DRIVE_REMOTE: u32 = 4;

fn idle_ms() -> u32 {
    let mut last = LastInput { size: 8, tick: 0 };
    // If idle time cannot be queried, treat the PC as busy.
    match unsafe { GetLastInputInfo(&mut last) } {
        0 => 0,
        _ => unsafe { GetTickCount() }.wrapping_sub(last.tick),
    }
}

/// Network drives are slow and can disconnect anytime, so skip indexing them.
fn on_network(path: &Path) -> bool {
    let Some(Component::Prefix(prefix)) = path.components().next() else { return true };
    match prefix.kind() {
        Prefix::Disk(drive) | Prefix::VerbatimDisk(drive) => {
            let root: Vec<u16> = format!("{}:\\", char::from(drive)).encode_utf16().chain([0]).collect();
            unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_REMOTE }
        }
        _ => true,
    }
}

/// Reads one batch. Returns whether unread files remain and whether this batch made progress.
/// An OCR failure does not block the model pass, and vice versa.
fn pass(roots: &[PathBuf]) -> bool {
    let Ok(exe) = host_exe() else { return false };
    let model = smart::model();
    let embedding = model.enabled && !model.embed.is_empty();
    let mut pictures: Cache<String> = Cache::open(OCR_CACHE);
    let mut vectors = embedding.then(|| smart::vectors(&model));
    let mut now = Progress::default();
    let (mut reading, mut thinking) = (true, true);
    let mut more = false;
    for root in roots {
        let (docs, _) = smart::collect(root, &PICTURES, WALKED, true);
        let unread = |cache: &Cache<String>| docs.iter().filter(|d| cache.get(d).is_none()).count();
        let before = unread(&pictures);
        // Each batch reads from only one folder; remaining folders are just counted.
        if reading && before > 0 {
            if let Ok(left) = smart::read_images(&exe, &docs, &mut pictures, BATCH, PATIENCE) {
                more |= left > 0 && left < before;
            }
            reading = false;
        }
        now.images += docs.len() - unread(&pictures);
        now.images_total += docs.len();
        let Some(vectors) = &mut vectors else { continue };
        let (docs, _) = smart::collect(root, &TEXTS, WALKED, true);
        let unread = |cache: &Cache<Vec<f32>>| docs.iter().filter(|d| cache.get(d).is_none()).count();
        let before = unread(vectors);
        if thinking && before > 0 {
            if let Ok(left) = smart::embed_docs(&model, &docs, vectors, BATCH, PATIENCE) {
                more |= left > 0 && left < before;
            }
            thinking = false;
        }
        now.documents += docs.len() - unread(vectors);
        now.documents_total += docs.len();
    }
    // If a later folder still has work and this batch used its quota, continue right away.
    more |= (!reading || !thinking) && (now.images < now.images_total || now.documents < now.documents_total) && now != *lock(&PROGRESS);
    *lock(&PROGRESS) = now;
    more
}

/// Only one window (process) runs indexing. Once acquired, hold the lock until process exit.
fn only_indexer() -> bool {
    let name: Vec<u16> = "Local\\SavvyFolder.index".encode_utf16().chain([0]).collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle == 0 || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if handle != 0 {
            unsafe { CloseHandle(handle) };
        }
        return false;
    }
    true
}

pub(crate) fn start() {
    std::thread::spawn(|| {
        let mut wait = Duration::from_secs(30);
        let mut mine = false;
        loop {
            std::thread::sleep(wait);
            let index = load_settings(&data_dir()).index;
            wait = Duration::from_secs(30);
            if !index.enabled || index.roots.is_empty() || idle_ms() < IDLE_MS {
                continue;
            }
            // When the window holding the lock closes, another window takes over.
            mine = mine || only_indexer();
            if !mine {
                continue;
            }
            // If everything is read, model is disabled, or OCR pack is missing, sleep longer before rechecking.
            wait = if pass(&index.roots) { Duration::from_secs(2) } else { REST };
        }
    });
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexView {
    enabled: bool,
    roots: Vec<PathBuf>,
    progress: Progress,
}

fn view(index: IndexSettings) -> IndexView {
    IndexView { enabled: index.enabled, roots: index.roots, progress: *lock(&PROGRESS) }
}

/// Deduplicates entries. Newly added folders must exist locally; previously chosen folders that
/// are currently missing (e.g., unplugged USB) are kept.
fn checked(roots: Vec<PathBuf>, old: &[PathBuf]) -> Result<Vec<PathBuf>, SfeError> {
    let mut kept: Vec<PathBuf> = Vec::new();
    for root in roots {
        // `C:/a` to `C:\a`: Windows OCR rejects forward slashes.
        let root: PathBuf = root.components().collect();
        if kept.iter().any(|k| same_place(k, &root)) {
            continue;
        }
        if !old.iter().any(|o| same_place(o, &root)) && (!root.is_absolute() || on_network(&root) || !root.is_dir()) {
            return Err(SfeError::new(ErrorCode::Invalid, "Chỉ lập chỉ mục được thư mục có trên máy này."));
        }
        kept.push(root);
    }
    Ok(kept)
}

#[tauri::command(async)]
pub fn index_settings() -> IndexView {
    view(load_settings(&data_dir()).index)
}

#[tauri::command(async)]
pub fn set_index_settings(enabled: bool, roots: Vec<PathBuf>) -> Result<IndexView, SfeError> {
    let saved = update_settings(&data_dir(), |all| {
        all.index = IndexSettings { enabled, roots: checked(roots, &all.index.roots)? };
        Ok(())
    })?;
    Ok(view(saved.index))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_folders_that_exist_can_be_indexed() {
        let dir = tempfile::tempdir().unwrap();
        let here = dir.path().to_path_buf();
        let shouting = PathBuf::from(here.to_string_lossy().to_uppercase());
        assert_eq!(checked(vec![here.clone(), shouting], &[]).unwrap(), [here.clone()]);
        assert!(checked(vec![here.join("không có")], &[]).is_err());
        assert_eq!(checked(vec![here.join("đã rút")], &[here.join("đã rút")]).unwrap(), [here.join("đã rút")]);
        for bad in [r"\\máy\chung", "//máy/chung", "tương đối"] {
            assert!(checked(vec![PathBuf::from(bad)], &[]).is_err(), "{bad}");
        }
    }
}
