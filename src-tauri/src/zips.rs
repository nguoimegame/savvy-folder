//! Archive compress/extract state: last entered password, active job, and temporary extraction
//! directory.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sfe_core::archive::{Job, extract_with};
use sfe_core::error::SfeError;
use sfe_core::sync::lock;

use crate::support::Working;

/// Last entered password, kept in memory for this run only.
static PASSWORD: Mutex<Option<String>> = Mutex::new(None);
static RUNNING: Mutex<Option<Arc<Job>>> = Mutex::new(None);

pub(crate) fn password() -> Option<String> {
    lock(&PASSWORD).clone()
}

/// Active job; cleared on drop. If two jobs run at once, the progress bar tracks the later one.
pub(crate) struct Running(pub Arc<Job>, #[expect(dead_code, reason = "held until drop")] Working);

impl Running {
    pub(crate) fn start() -> Self {
        let job = Arc::new(Job::default());
        *lock(&RUNNING) = Some(job.clone());
        Self(job, Working::start())
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut now = lock(&RUNNING);
        if now.as_ref().is_some_and(|job| Arc::ptr_eq(job, &self.0)) {
            *now = None;
        }
    }
}

#[derive(Serialize)]
pub struct ZipProgress {
    done: u64,
    total: u64,
}

#[tauri::command]
pub fn zip_password(password: String) {
    *lock(&PASSWORD) = Some(password);
}

#[tauri::command]
pub fn zip_progress() -> Option<ZipProgress> {
    lock(&RUNNING).as_ref().map(|job| ZipProgress { done: job.done(), total: job.total() })
}

#[tauri::command]
pub fn zip_cancel() {
    if let Some(job) = lock(&RUNNING).as_ref() {
        job.cancel();
    }
}

/// Just Cut from inside a ZIP file. Items are removed from the ZIP only after the app finishes
/// pasting them to the new location.
pub(crate) struct ZipCut {
    pub archive: PathBuf,
    pub inner: String,
    pub names: Vec<String>,
    /// Temporarily extracted copy currently on the clipboard.
    pub staged: Vec<PathBuf>,
    /// ZIP mtime and size at cut time: if the ZIP changed, remove nothing.
    seen: Option<(std::time::SystemTime, u64)>,
}

static CUT: Mutex<Option<ZipCut>> = Mutex::new(None);

fn seen(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

pub(crate) fn remember_cut(archive: PathBuf, inner: String, names: Vec<String>, staged: Vec<PathBuf>) {
    let seen = seen(&archive);
    *lock(&CUT) = Some(ZipCut { archive, inner, names, staged, seen });
}

/// Cut record matching what is on the clipboard, if the ZIP has not changed since. Taken once.
pub(crate) fn take_cut(held: &[PathBuf]) -> Option<ZipCut> {
    let mut cut = lock(&CUT);
    let matches = cut.as_ref().is_some_and(|c| c.staged == held && c.seen.is_some() && c.seen == seen(&c.archive));
    matches.then(|| cut.take()).flatten()
}

/// Temporary extraction location for all running app instances.
fn staging() -> PathBuf {
    std::env::temp_dir().join("sfe-zip")
}

/// Extract several items into a new temp folder, one per call so file names are preserved.
pub(crate) fn unzip_to_temp(archive: &Path, inner: &str, names: &[String]) -> Result<Vec<PathBuf>, SfeError> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let run = staging().join(format!("{:x}", std::process::id()));
    let dir = run.join(NEXT.fetch_add(1, Ordering::Relaxed).to_string());
    std::fs::create_dir_all(&dir).map_err(|e| SfeError::from_io(&e))?;
    extract_with(archive, inner, names, &dir, password().as_deref(), &Job::default())
}

/// Whether this file is inside the ZIP temp folder.
pub(crate) fn is_staged(path: &Path) -> bool {
    path.starts_with(staging())
}
