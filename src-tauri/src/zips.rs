//! Trạng thái của việc nén, giải nén: mật khẩu vừa gõ, việc đang chạy và chỗ giải nén tạm.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sfe_core::archive::{Job, extract_with};
use sfe_core::error::SfeError;
use sfe_core::sync::lock;

/// Mật khẩu gõ lần cuối, chỉ giữ trong bộ nhớ của lần chạy này.
static PASSWORD: Mutex<Option<String>> = Mutex::new(None);
static RUNNING: Mutex<Option<Arc<Job>>> = Mutex::new(None);

pub(crate) fn password() -> Option<String> {
    lock(&PASSWORD).clone()
}

/// Việc đang chạy; thả ra là hết. Hai việc cùng lúc thì thanh tiến độ theo việc sau.
pub(crate) struct Running(pub Arc<Job>);

impl Running {
    pub(crate) fn start() -> Self {
        let job = Arc::new(Job::default());
        *lock(&RUNNING) = Some(job.clone());
        Self(job)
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

/// Vừa Cắt từ trong một file ZIP. Chỉ bỏ mục khỏi ZIP sau khi app đã dán xong chúng ra chỗ mới.
pub(crate) struct ZipCut {
    pub archive: PathBuf,
    pub inner: String,
    pub names: Vec<String>,
    /// Bản giải nén tạm đang nằm trên clipboard.
    pub staged: Vec<PathBuf>,
    /// Giờ sửa và cỡ của ZIP lúc cắt: ZIP đã đổi thì không bỏ gì nữa.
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

/// Lần cắt ứng với những gì đang nằm trên clipboard, nếu ZIP chưa đổi từ lúc đó. Lấy ra một lần.
pub(crate) fn take_cut(held: &[PathBuf]) -> Option<ZipCut> {
    let mut cut = lock(&CUT);
    let matches = cut.as_ref().is_some_and(|c| c.staged == held && c.seen.is_some() && c.seen == seen(&c.archive));
    matches.then(|| cut.take()).flatten()
}

/// Nơi giải nén tạm của mọi bản app đang chạy.
fn staging() -> PathBuf {
    std::env::temp_dir().join("sfe-zip")
}

/// Giải nén vài mục ra một thư mục tạm mới, mỗi lần một cái nên tên file được giữ nguyên.
pub(crate) fn unzip_to_temp(archive: &Path, inner: &str, names: &[String]) -> Result<Vec<PathBuf>, SfeError> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let run = staging().join(format!("{:x}", std::process::id()));
    let dir = run.join(NEXT.fetch_add(1, Ordering::Relaxed).to_string());
    std::fs::create_dir_all(&dir).map_err(|e| SfeError::from_io(&e))?;
    extract_with(archive, inner, names, &dir, password().as_deref(), &Job::default())
}

/// File này nằm trong thư mục tạm của ZIP.
pub(crate) fn is_staged(path: &Path) -> bool {
    path.starts_with(staging())
}
