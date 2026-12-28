//! Lệnh tự đặt, hàng đợi sao chép, trạng thái Git và đổi ảnh.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sfe_core::copyqueue::{self, Control};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::gitstatus::{self, GitStatus};
use sfe_core::path::plain;
use sfe_core::settings::{UserCommand, data_dir, load_settings, update_settings};
use tauri::State;

use crate::commands::{Sessions, blocking, lock};

fn invalid(what: &str) -> SfeError {
    SfeError::new(ErrorCode::Invalid, what)
}

#[tauri::command(async)]
pub fn user_commands() -> Vec<UserCommand> {
    load_settings(&data_dir()).commands
}

#[tauri::command(async)]
pub fn set_user_commands(commands: Vec<UserCommand>) -> Result<(), SfeError> {
    update_settings(&data_dir(), |settings| {
        settings.commands = commands;
        Ok(())
    })
    .map(drop)
}

/// Thư mục đang mở của phiên, dạng chương trình ngoài hiểu được.
fn folder_of(sessions: &Sessions, session: u32) -> Result<PathBuf, SfeError> {
    let listing = sessions.folder(session)?;
    if listing.archive().is_some() {
        return Err(crate::commands::inside_zip());
    }
    Ok(plain(listing.dir()))
}

/// Chạy lệnh đã lưu theo tên. Giao diện không gửi được dòng lệnh tùy ý ở bước này.
#[tauri::command]
pub async fn run_user_command(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>, name: String) -> Result<(), SfeError> {
    let dir = folder_of(&sessions, session)?;
    let paths = if ids.is_empty() { Vec::new() } else { sessions.shell_paths(session, &ids)? };
    let paths: Vec<String> = paths.iter().map(|p| plain(p).to_string_lossy().into_owned()).collect();
    blocking(move || {
        let command = load_settings(&data_dir()).commands.into_iter().find(|c| c.name == name).ok_or_else(|| invalid("Không còn lệnh này."))?;
        let args = sfe_core::usercmd::arguments(&command.args, &dir.to_string_lossy(), &paths).ok_or_else(|| invalid("Lệnh này cần chọn một mục trước."))?;
        std::process::Command::new(&command.program)
            .args(args)
            .current_dir(&dir)
            .spawn()
            .map(drop)
            .map_err(|e| SfeError::new(ErrorCode::Io, format!("Không chạy được {}: {e}", command.program)))
    })
    .await
}

/// Hàng đợi sao chép: mỗi lúc một đợt, đợt sau chờ.
#[derive(Default)]
pub struct Queue {
    turn: Arc<Mutex<()>>,
    current: Arc<Mutex<Option<Arc<Control>>>>,
    waiting: Arc<AtomicU32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueState {
    done: u64,
    total: u64,
    paused: bool,
    waiting: u32,
}

#[tauri::command(async)]
pub fn queue_state(queue: State<'_, Queue>) -> Option<QueueState> {
    let current = lock(&queue.current);
    let control = current.as_ref()?;
    Some(QueueState {
        done: control.done_bytes.load(Ordering::Relaxed),
        total: control.total_bytes.load(Ordering::Relaxed),
        paused: control.paused.load(Ordering::Relaxed),
        waiting: queue.waiting.load(Ordering::Relaxed),
    })
}

#[tauri::command(async)]
pub fn queue_control(queue: State<'_, Queue>, paused: Option<bool>, cancel: bool) {
    if let Some(control) = lock(&queue.current).as_ref() {
        if let Some(paused) = paused {
            control.paused.store(paused, Ordering::Relaxed);
        }
        if cancel {
            control.cancelled.store(true, Ordering::Relaxed);
        }
    }
}

fn said(outcome: &copyqueue::Outcome) -> String {
    let mut parts = vec![format!("Đã chép {} mục", outcome.created.len())];
    if outcome.cancelled {
        parts.push("Đã hủy".into());
    }
    if let Some((_, why)) = outcome.failed.first() {
        parts.push(format!("{} mục không chép được: {why}", outcome.failed.len()));
    }
    parts.join(" · ")
}

/// Chép những gì đang có trên clipboard vào thư mục đang mở, qua hàng đợi.
#[tauri::command]
pub async fn queue_paste(
    queue: State<'_, Queue>,
    files: State<'_, crate::fileops::Files>,
    sessions: State<'_, Sessions>,
    session: u32,
) -> Result<String, SfeError> {
    let dest = folder_of(&sessions, session)?;
    let (turn, current, waiting) = (queue.turn.clone(), queue.current.clone(), queue.waiting.clone());
    let journal = files.journal();
    blocking(move || {
        let Some((sources, cut)) = sfe_core::clipboard::read().filter(|(paths, _)| !paths.is_empty()) else {
            return Ok("Không có gì để dán".into());
        };
        if cut {
            return Err(invalid("Hàng đợi chỉ sao chép. Mục đang cắt thì dán thường."));
        }
        waiting.fetch_add(1, Ordering::Relaxed);
        let _turn = lock(&turn);
        waiting.fetch_sub(1, Ordering::Relaxed);
        let control = Arc::new(Control::default());
        *lock(&current) = Some(control.clone());
        let outcome = copyqueue::copy(&sources, &dest, &control);
        *lock(&current) = None;
        crate::fileops::record_copies(&journal, &outcome.created);
        Ok(said(&outcome))
    })
    .await
}

#[tauri::command]
pub async fn git_status(sessions: State<'_, Sessions>, path: String) -> Result<Option<GitStatus>, SfeError> {
    let dir = sessions.resolve(&path);
    blocking(move || Ok(gitstatus::status(&dir))).await
}

const FORMATS: [&str; 3] = ["jpg", "png", "bmp"];

#[tauri::command]
pub async fn convert_images(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>, format: String, max_side: u32) -> Result<String, SfeError> {
    use std::os::windows::ffi::OsStrExt;
    if !FORMATS.contains(&format.as_str()) {
        return Err(invalid("Không đổi được sang định dạng này."));
    }
    let paths = sessions.shell_paths(session, &ids)?;
    let exe = std::env::current_exe().map_err(|e| SfeError::from_io(&e))?;
    let exe = sfe_shell::host_beside(&exe);
    blocking(move || {
        let sources = paths.iter().map(|p: &PathBuf| Path::new(&plain(p)).as_os_str().encode_wide().collect()).collect();
        let (made, failed) = sfe_shell::convert_images(&exe, &sfe_shell::ImageJob { sources, format, max_side })?;
        let mut message = format!("Đã tạo {} ảnh", made.len());
        if failed > 0 {
            message = format!("{message} · {failed} mục không đọc được");
        }
        Ok(message)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_says_what_was_left_out() {
        let outcome = copyqueue::Outcome { created: vec!["a".into()], failed: vec![("b".into(), "bận".into())], cancelled: true };
        assert_eq!(said(&outcome), "Đã chép 1 mục · Đã hủy · 1 mục không chép được: bận");
    }
}
