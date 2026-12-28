//! Kéo file ra khỏi app: chạy vòng kéo của Windows trên luồng giao diện.

use std::path::PathBuf;
use std::sync::mpsc;

use sfe_core::error::{ErrorCode, SfeError};
use tauri::WebviewWindow;

fn failed(what: impl std::fmt::Display) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Không kéo được file: {what}"))
}

/// Gọi từ luồng nền; thao tác kéo chạy trên luồng giao diện đến khi người dùng thả.
pub fn start(window: WebviewWindow, paths: Vec<PathBuf>) -> Result<&'static str, SfeError> {
    let (tx, rx) = mpsc::channel();
    let handle = window.hwnd().map_err(failed)?.0 as isize;
    window
        .run_on_main_thread(move || {
            let _ = tx.send(sfe_shell::drag(handle, &paths).map(|dropped| if dropped { "dropped" } else { "cancelled" }));
        })
        .map_err(failed)?;
    rx.recv().map_err(failed)?
}
