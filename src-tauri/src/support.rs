//! Shared helpers for Tauri commands.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::settings::{Settings, data_dir, update_settings};
use sfe_shell::{ShellHost, host_beside};
use tauri::State;

/// Runs potentially slow blocking calls on a separate thread so they don't stall UI commands.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SfeError> + Send + 'static,
) -> Result<T, SfeError> {
    tauri::async_runtime::spawn_blocking(work).await.unwrap_or_else(|e| Err(SfeError::new(ErrorCode::Io, e.to_string())))
}

/// Delegates a task to the Shell helper process. It may block on a user menu or dialog.
pub(crate) async fn on_shell<T: Send + 'static>(
    shell: State<'_, Arc<ShellHost>>,
    work: impl FnOnce(&ShellHost) -> Result<T, SfeError> + Send + 'static,
) -> Result<T, SfeError> {
    let shell = shell.inner().clone();
    blocking(move || work(&shell)).await
}

static WORKING: AtomicU32 = AtomicU32::new(0);

/// Held while files are being written, so an update does not close the app midway.
pub(crate) struct Working(());

impl Working {
    pub(crate) fn start() -> Self {
        WORKING.fetch_add(1, Ordering::SeqCst);
        Self(())
    }

    pub(crate) fn any() -> bool {
        WORKING.load(Ordering::SeqCst) > 0
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        WORKING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// App executable path.
pub(crate) fn app_exe() -> Result<PathBuf, SfeError> {
    std::env::current_exe().map_err(|e| SfeError::from_io(&e))
}

/// `sfe-shell-host.exe`, for one-shot tasks that exit on completion.
pub(crate) fn host_exe() -> Result<PathBuf, SfeError> {
    Ok(host_beside(&app_exe()?))
}

/// Updates settings and writes them back.
pub(crate) fn change_settings(change: impl FnOnce(&mut Settings)) -> Result<(), SfeError> {
    update_settings(&data_dir(), |settings| {
        change(settings);
        Ok(())
    })
    .map(drop)
}
