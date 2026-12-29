//! Chỉ mục nền: đọc trước ảnh, PDF và tài liệu của các thư mục đã chọn, khi máy đang rảnh.

use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::path::same_place;
use sfe_core::settings::{IndexSettings, data_dir, load_settings, update_settings};
use sfe_core::sync::lock;

use crate::smart::{self, Cache, OCR_CACHE, PICTURES, TEXTS, WALKED};
use crate::support::host_exe;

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
    fn CreateMutexW(attributes: *const std::ffi::c_void, owned: i32, name: *const u16) -> isize;
    fn CloseHandle(handle: isize) -> i32;
    fn GetLastError() -> u32;
}

const ERROR_ALREADY_EXISTS: u32 = 183;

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
    let Some(Component::Prefix(prefix)) = path.components().next() else { return true };
    match prefix.kind() {
        Prefix::Disk(drive) | Prefix::VerbatimDisk(drive) => {
            let root: Vec<u16> = format!("{}:\\", char::from(drive)).encode_utf16().chain([0]).collect();
            unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_REMOTE }
        }
        _ => true,
    }
}

/// Đọc một đợt. Trả về còn file chưa đọc và đợt này có đọc thêm được gì hay không.
/// OCR hỏng không chặn phần model, và ngược lại.
fn pass(roots: &[PathBuf]) -> bool {
    let Ok(exe) = host_exe() else { return false };
    let model = smart::model();
    let embedding = model.enabled && !model.embed.is_empty();
    let mut pictures: Cache<String> = Cache::open(OCR_CACHE);
    let mut vectors = embedding.then(|| smart::vectors(&model));
    let mut now = Progress::default();
    let (mut reading, mut thinking) = (true, true);
    let mut more = false;
    for root in roots {
        let (docs, _) = smart::collect(root, &PICTURES, WALKED, true);
        let unread = |cache: &Cache<String>| docs.iter().filter(|d| cache.get(d).is_none()).count();
        let before = unread(&pictures);
        // Mỗi đợt chỉ đọc ở một thư mục, các thư mục còn lại chỉ đếm.
        if reading && before > 0 {
            if let Ok(left) = smart::read_images(&exe, &docs, &mut pictures, BATCH, PATIENCE) {
                more |= left > 0 && left < before;
            }
            reading = false;
        }
        now.images += docs.len() - unread(&pictures);
        now.images_total += docs.len();
        let Some(vectors) = &mut vectors else { continue };
        let (docs, _) = smart::collect(root, &TEXTS, WALKED, true);
        let unread = |cache: &Cache<Vec<f32>>| docs.iter().filter(|d| cache.get(d).is_none()).count();
        let before = unread(vectors);
        if thinking && before > 0 {
            if let Ok(left) = smart::embed_docs(&model, &docs, vectors, BATCH, PATIENCE) {
                more |= left > 0 && left < before;
            }
            thinking = false;
        }
        now.documents += docs.len() - unread(vectors);
        now.documents_total += docs.len();
    }
    // Thư mục sau còn việc mà đợt này đã dùng hết lượt thì cũng làm tiếp ngay.
    more |= (!reading || !thinking) && (now.images < now.images_total || now.documents < now.documents_total) && now != *lock(&PROGRESS);
    *lock(&PROGRESS) = now;
    more
}

/// Chỉ một cửa sổ (một tiến trình) lập chỉ mục. Giữ được khóa thì giữ tới khi tiến trình thoát.
fn only_indexer() -> bool {
    let name: Vec<u16> = "Local\\SavvyFolder.index".encode_utf16().chain([0]).collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle == 0 || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if handle != 0 {
            unsafe { CloseHandle(handle) };
        }
        return false;
    }
    true
}

pub(crate) fn start() {
    std::thread::spawn(|| {
        let mut wait = Duration::from_secs(30);
        let mut mine = false;
        loop {
            std::thread::sleep(wait);
            let index = load_settings(&data_dir()).index;
            wait = Duration::from_secs(30);
            if !index.enabled || index.roots.is_empty() || idle_ms() < IDLE_MS {
                continue;
            }
            // Cửa sổ đang giữ việc này đóng rồi thì cửa sổ khác nhận thay.
            mine = mine || only_indexer();
            if !mine {
                continue;
            }
            // Đã đọc hết, model tắt, máy thiếu gói OCR... thì nghỉ lâu rồi xem lại.
            wait = if pass(&index.roots) { Duration::from_secs(2) } else { REST };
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

/// Bỏ mục trùng. Thư mục mới thêm phải có trên máy này; thư mục đã chọn mà nay mất (rút USB)
/// vẫn được giữ.
fn checked(roots: Vec<PathBuf>, old: &[PathBuf]) -> Result<Vec<PathBuf>, SfeError> {
    let mut kept: Vec<PathBuf> = Vec::new();
    for root in roots {
        // `C:/a` thành `C:\a`: OCR của Windows không nhận dấu gạch xuôi.
        let root: PathBuf = root.components().collect();
        if kept.iter().any(|k| same_place(k, &root)) {
            continue;
        }
        if !old.iter().any(|o| same_place(o, &root)) && (!root.is_absolute() || on_network(&root) || !root.is_dir()) {
            return Err(SfeError::new(ErrorCode::Invalid, "Chỉ lập chỉ mục được thư mục có trên máy này."));
        }
        kept.push(root);
    }
    Ok(kept)
}

#[tauri::command(async)]
pub fn index_settings() -> IndexView {
    view(load_settings(&data_dir()).index)
}

#[tauri::command(async)]
pub fn set_index_settings(enabled: bool, roots: Vec<PathBuf>) -> Result<IndexView, SfeError> {
    let saved = update_settings(&data_dir(), |all| {
        all.index = IndexSettings { enabled, roots: checked(roots, &all.index.roots)? };
        Ok(())
    })?;
    Ok(view(saved.index))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_folders_that_exist_can_be_indexed() {
        let dir = tempfile::tempdir().unwrap();
        let here = dir.path().to_path_buf();
        let shouting = PathBuf::from(here.to_string_lossy().to_uppercase());
        assert_eq!(checked(vec![here.clone(), shouting], &[]).unwrap(), [here.clone()]);
        assert!(checked(vec![here.join("không có")], &[]).is_err());
        assert_eq!(checked(vec![here.join("đã rút")], &[here.join("đã rút")]).unwrap(), [here.join("đã rút")]);
        for bad in [r"\\máy\chung", "//máy/chung", "tương đối"] {
            assert!(checked(vec![PathBuf::from(bad)], &[]).is_err(), "{bad}");
        }
    }
}
