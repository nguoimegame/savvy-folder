//! Đồ dùng chung của các lệnh Tauri.

use std::path::PathBuf;
use std::sync::Arc;

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::settings::{Settings, data_dir, update_settings};
use sfe_shell::{ShellHost, host_beside};
use tauri::State;

/// Lời gọi có thể đứng chờ lâu thì chạy trên luồng riêng, không chiếm luồng phục vụ giao diện.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SfeError> + Send + 'static,
) -> Result<T, SfeError> {
    tauri::async_runtime::spawn_blocking(work).await.unwrap_or_else(|e| Err(SfeError::new(ErrorCode::Io, e.to_string())))
}

/// Nhờ tiến trình phụ của Shell một việc. Nó có thể đứng chờ người dùng ở một menu hay hộp thoại.
pub(crate) async fn on_shell<T: Send + 'static>(
    shell: State<'_, Arc<ShellHost>>,
    work: impl FnOnce(&ShellHost) -> Result<T, SfeError> + Send + 'static,
) -> Result<T, SfeError> {
    let shell = shell.inner().clone();
    blocking(move || work(&shell)).await
}

/// File chạy của app.
pub(crate) fn app_exe() -> Result<PathBuf, SfeError> {
    std::env::current_exe().map_err(|e| SfeError::from_io(&e))
}

/// `sfe-shell-host.exe`, cho những việc chạy một lần rồi thoát.
pub(crate) fn host_exe() -> Result<PathBuf, SfeError> {
    Ok(host_beside(&app_exe()?))
}

/// Sửa cài đặt rồi ghi lại.
pub(crate) fn change_settings(change: impl FnOnce(&mut Settings)) -> Result<(), SfeError> {
    update_settings(&data_dir(), |settings| {
        change(settings);
        Ok(())
    })
    .map(drop)
}
