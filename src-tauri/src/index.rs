//! Chỉ mục nền: đọc trước ảnh, PDF và tài liệu của các thư mục đã chọn, khi máy đang rảnh.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::settings::{IndexSettings, data_dir, load_settings};
use sfe_core::sync::lock;

use crate::smart::{self, Cache, OCR_CACHE, PICTURES, TEXTS, WALKED};
use crate::support::{change_settings, host_exe};

/// Mỗi đợt một ít, để người dùng quay lại máy là dừng ngay được.
const BATCH: usize = 25;
const PATIENCE: Duration = Duration::from_secs(30);
/// Không đụng chuột, phím chừng này mới đọc.
const IDLE_MS: u32 = 60_000;
/// Đã đọc hết thì lâu lâu mới xem lại.
const REST: Duration = Duration::from_secs(300);

/// Số file đã đọc trên số file thuộc loại đọc được, theo lần xem gần nhất.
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
}

const DRIVE_REMOTE: u32 = 4;

fn idle_ms() -> u32 {
    let mut last = LastInput { size: 8, tick: 0 };
    // Không hỏi được thì coi như đang bận.
    match unsafe { GetLastInputInfo(&mut last) } {
        0 => 0,
        _ => unsafe { GetTickCount() }.wrapping_sub(last.tick),
    }
}

/// Ổ mạng đọc chậm và có thể mất bất cứ lúc nào, nên không lập chỉ mục.
fn on_network(path: &Path) -> bool {
    let text = path.to_string_lossy();
    if text.starts_with(r"\\") {
        return true;
    }
    let root: Vec<u16> = text.chars().take(2).chain(['\\']).collect::<String>().encode_utf16().chain([0]).collect();
    unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_REMOTE }
}

/// Đọc một đợt. Trả về còn file chưa đọc hay không.
fn pass(roots: &[PathBuf]) -> Result<bool, SfeError> {
    let exe = host_exe()?;
    let model = smart::model();
    let embedding = model.enabled && !model.embed.is_empty();
    let mut pictures: Cache<String> = Cache::open(OCR_CACHE);
    let mut vectors = embedding.then(|| smart::vectors(&model));
    let mut now = Progress::default();
    let mut more = false;
    for root in roots {
        let (docs, _) = smart::collect(root, &PICTURES, WALKED, true);
        // Một đợt chỉ đọc ở một thư mục, các thư mục còn lại chỉ đếm.
        let left = smart::read_images(&exe, &docs, &mut pictures, if more { 0 } else { BATCH }, PATIENCE)?;
        let left = if more { docs.iter().filter(|d| pictures.get(d).is_none()).count() } else { left };
        now.images += docs.len() - left;
        now.images_total += docs.len();
        more |= left > 0;
        if let Some(vectors) = &mut vectors {
            let (docs, _) = smart::collect(root, &TEXTS, WALKED, true);
            let left = smart::embed_docs(&model, &docs, vectors, if more { 0 } else { BATCH }, PATIENCE)?;
            now.documents += docs.len() - left;
            now.documents_total += docs.len();
            more |= left > 0;
        }
    }
    *lock(&PROGRESS) = now;
    Ok(more)
}

pub(crate) fn start() {
    std::thread::spawn(|| {
        let mut wait = Duration::from_secs(30);
        loop {
            std::thread::sleep(wait);
            let index = load_settings(&data_dir()).index;
            wait = Duration::from_secs(30);
            if !index.enabled || index.roots.is_empty() || idle_ms() < IDLE_MS {
                continue;
            }
            // Model tắt, máy thiếu gói OCR... thì nghỉ lâu rồi thử lại.
            wait = match pass(&index.roots) {
                Ok(true) => Duration::from_secs(2),
                Ok(false) | Err(_) => REST,
            };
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

fn checked(roots: Vec<PathBuf>) -> Result<Vec<PathBuf>, SfeError> {
    let mut kept: Vec<PathBuf> = Vec::new();
    for root in roots {
        if !root.is_absolute() || on_network(&root) || !root.is_dir() {
            return Err(SfeError::new(ErrorCode::Invalid, "Chỉ lập chỉ mục được thư mục có trên máy này."));
        }
        if !kept.iter().any(|k| sfe_core::path::same_place(k, &root)) {
            kept.push(root);
        }
    }
    Ok(kept)
}

#[tauri::command(async)]
pub fn index_settings() -> IndexView {
    view(load_settings(&data_dir()).index)
}

#[tauri::command(async)]
pub fn set_index_settings(enabled: bool, roots: Vec<PathBuf>) -> Result<IndexView, SfeError> {
    // Thư mục đã chọn mà nay mất (rút USB) vẫn được giữ, chỉ thư mục mới thêm mới phải kiểm.
    let old = load_settings(&data_dir()).index.roots;
    let added = checked(roots.iter().filter(|r| !old.contains(r)).cloned().collect())?;
    let index = IndexSettings { enabled, roots: roots.into_iter().filter(|r| old.contains(r) || added.contains(r)).collect() };
    let saved = index.clone();
    change_settings(|all| all.index = saved)?;
    Ok(view(index))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_folders_that_exist_can_be_indexed() {
        let dir = tempfile::tempdir().unwrap();
        let here = dir.path().to_path_buf();
        assert_eq!(checked(vec![here.clone(), here.clone()]).unwrap(), [here.clone()]);
        assert!(checked(vec![here.join("không có")]).is_err());
        assert!(checked(vec![PathBuf::from(r"\\máy\chung")]).is_err());
        assert!(checked(vec![PathBuf::from("tương đối")]).is_err());
    }
}
