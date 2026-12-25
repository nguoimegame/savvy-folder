//! Kéo file từ app sang app khác bằng OLE của Windows. Giai đoạn này chỉ cho sao chép.

use std::path::PathBuf;
use std::sync::mpsc;

use drag::{DragItem, DragMode, DragResult, Image, Options};
use sfe_core::error::{ErrorCode, SfeError};
use tauri::WebviewWindow;

fn failed(what: impl std::fmt::Display) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Không kéo được file: {what}"))
}

/// Gọi từ luồng nền; thao tác kéo chạy trên luồng giao diện đến khi người dùng thả.
pub fn start(window: WebviewWindow, paths: Vec<PathBuf>) -> Result<&'static str, SfeError> {
    let (tx, rx) = mpsc::channel();
    let dropped = tx.clone();
    let source = window.clone();
    window
        .run_on_main_thread(move || {
            let started = drag::start_drag(
                &source,
                DragItem::Files(paths),
                Image::Raw(include_bytes!("../icons/drag.png").to_vec()),
                move |result, _| {
                    let _ = dropped.send(Ok(match result {
                        DragResult::Dropped => "dropped",
                        DragResult::Cancel => "cancelled",
                    }));
                },
                Options { skip_animatation_on_cancel_or_failure: false, mode: DragMode::Copy },
            );
            if let Err(e) = started {
                let _ = tx.send(Err(failed(e)));
            }
        })
        .map_err(failed)?;
    rx.recv().map_err(failed)?
}
