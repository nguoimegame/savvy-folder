//! Nén, giải nén, và thêm file vào một file ZIP đang mở.

use std::path::{Path, PathBuf};

use sfe_core::archive::{Job, add, compress_with, extract_other, extract_with, is_other_archive};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::free_name;
use tauri::State;

use super::Files;
use super::engine::{OpSummary, created};
use crate::sessions::Sessions;
use crate::support::blocking;
use crate::zips::{Running, is_staged, password};

/// Nén các mục đang chọn thành một file ZIP cạnh chúng.
#[tauri::command]
pub async fn zip_compress(files: State<'_, Files>, sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<OpSummary, SfeError> {
    let dir = sessions.shell_dir(session)?;
    let paths = sessions.shell_paths(session, &sessions.folder(session)?.in_order(&ids))?;
    let journal = files.journal();
    blocking(move || {
        let Some(first) = paths.first() else { return Ok(OpSummary::only("Chưa chọn gì để nén")) };
        let stem = if first.is_dir() { first.file_name() } else { first.file_stem() };
        let out = dir.join(free_name(&dir, &stem.unwrap_or_default().to_string_lossy(), ".zip"));
        compress_with(&paths, &out, &Running::start().0)?;
        Ok(created(&journal, &[out], format!("Đã nén {} mục", paths.len())))
    })
    .await
}

/// Một thư mục mới mang tên file ZIP, nằm cạnh nó.
fn beside(archive: &Path) -> Result<PathBuf, SfeError> {
    let dir = archive.parent().ok_or_else(|| SfeError::new(ErrorCode::Invalid, "Không có thư mục chứa."))?;
    let out = dir.join(free_name(dir, &archive.file_stem().unwrap_or_default().to_string_lossy(), ""));
    std::fs::create_dir(&out).map_err(|e| SfeError::from_io(&e))?;
    Ok(out)
}

/// Giải nén một file nén vào thư mục mới `out`. ZIP dùng kiểu nén lạ thì nhờ `tar.exe` của Windows.
fn unpack(archive: &Path, inner: &str, only: &[String], out: &Path, job: &Job) -> Result<(), SfeError> {
    if is_other_archive(archive) {
        return extract_other(archive, out, password().as_deref(), job);
    }
    match extract_with(archive, inner, only, out, password().as_deref(), job) {
        Err(e) if e.code == ErrorCode::Unsupported && inner.is_empty() && only.is_empty() => {
            let _ = std::fs::remove_dir_all(out);
            std::fs::create_dir(out).map_err(|e| SfeError::from_io(&e))?;
            extract_other(archive, out, None, job).map_err(|_| e)
        }
        done => done.map(drop),
    }
}

/// Giải nén: các file nén đang chọn, hoặc (đang ở trong ZIP) các mục đang chọn; `ids` rỗng là tất cả.
#[tauri::command]
pub async fn zip_extract(files: State<'_, Files>, sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<OpSummary, SfeError> {
    let listing = sessions.folder(session)?;
    let journal = files.journal();
    let jobs: Vec<(PathBuf, String, Vec<String>)> = match listing.archive() {
        Some((archive, inner)) => vec![(archive.clone(), inner.clone(), listing.names_of(&ids))],
        None => sessions.shell_paths(session, &ids)?.into_iter().map(|p| (p, String::new(), Vec::new())).collect(),
    };
    let inside = listing.archive().is_some();
    blocking(move || {
        let running = Running::start();
        let mut made = Vec::new();
        for (archive, inner, only) in jobs {
            let out = beside(&archive)?;
            if let Err(e) = unpack(&archive, &inner, &only, &out, &running.0) {
                // Hủy hay sai mật khẩu thì dọn thư mục vừa tạo; lỗi khác giữ phần đã ra để Ctrl Z dọn được.
                if matches!(e.code, ErrorCode::Password | ErrorCode::Cancelled) {
                    let _ = std::fs::remove_dir_all(&out);
                } else {
                    made.push(out);
                }
                created(&journal, &made, String::new());
                return Err(e);
            }
            made.push(out);
        }
        let message = match made.first() {
            Some(first) if inside => format!("Đã giải nén vào {}", first.display()),
            _ => format!("Đã giải nén {} file nén", made.len()),
        };
        let mut summary = created(&journal, &made, message);
        if inside {
            summary.names.clear();
        }
        Ok(summary)
    })
    .await
}

/// Thêm file, thư mục vào thư mục đang mở bên trong một file ZIP.
pub(super) async fn add_to_zip(archive: PathBuf, inner: String, paths: Vec<PathBuf>) -> Result<OpSummary, SfeError> {
    // Kéo nhầm trong cùng file ZIP chỉ tạo ra bản trùng.
    if paths.iter().all(|p| is_staged(p)) {
        return Ok(OpSummary::only(""));
    }
    blocking(move || {
        let running = Running::start();
        add(&archive, &inner, &paths, &running.0)?;
        Ok(OpSummary::only(&format!("Đã thêm {} mục vào file ZIP", paths.len())))
    })
    .await
}
