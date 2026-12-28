//! Trạng thái của việc nén, giải nén: mật khẩu vừa gõ và việc đang chạy.

use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use sfe_core::archive::Job;

/// Mật khẩu gõ lần cuối, chỉ giữ trong bộ nhớ của lần chạy này.
static PASSWORD: Mutex<Option<String>> = Mutex::new(None);
static RUNNING: Mutex<Option<Arc<Job>>> = Mutex::new(None);

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|p| p.into_inner())
}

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
