//! Nhớ file loại nào hay được chuyển đi đâu, để đề xuất nơi chuyển.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::path::{key, same_place};
use crate::sync::lock;

/// Nhiều hơn thế này thì bỏ cặp lâu không dùng nhất.
const KEPT: usize = 500;
const SHOWN: usize = 3;
/// Sau chừng này một lần chuyển chỉ còn tính một nửa.
const HALF_MS: f64 = 30.0 * 86_400_000.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Learned {
    ext: String,
    folder: String,
    count: u32,
    last_ms: i64,
}

static SAVING: Mutex<()> = Mutex::new(());

fn file_of(data: &Path) -> PathBuf {
    data.join("moves.json")
}

fn read(data: &Path) -> Vec<Learned> {
    std::fs::read(file_of(data)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn ext_of(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Ghi các file vừa chuyển, mỗi mục là đường dẫn cũ và mới. Đổi tên tại chỗ không tính; ổ mạng
/// không nhớ, vì kiểm tra nó còn đó không có thể đứng chờ.
pub fn record(data: &Path, moved: &[(PathBuf, PathBuf)], now_ms: i64) {
    let found: Vec<(String, &Path)> = moved
        .iter()
        .filter_map(|(from, to)| {
            let folder = to.parent()?;
            let network = folder.as_os_str().to_string_lossy().starts_with(r"\\");
            (!network && from.parent().is_some_and(|parent| !same_place(parent, folder))).then(|| (ext_of(from), folder))
        })
        .collect();
    // Không có APPDATA thì `data` là đường dẫn tương đối: đừng ghi vào thư mục đang đứng.
    if found.is_empty() || !data.is_absolute() {
        return;
    }
    let _saving = lock(&SAVING);
    let mut all = read(data);
    for (ext, folder) in found {
        match all.iter_mut().find(|l| l.ext == ext && key(Path::new(&l.folder)) == key(folder)) {
            Some(known) => {
                known.count += 1;
                known.last_ms = now_ms;
            }
            None => all.push(Learned { ext, folder: folder.to_string_lossy().into_owned(), count: 1, last_ms: now_ms }),
        }
    }
    all.sort_by_key(|l| std::cmp::Reverse(l.last_ms));
    all.truncate(KEPT);
    let temp = data.join(format!("moves.{}.tmp", std::process::id()));
    // Ghi không được thì chỉ là lần sau thiếu một đề xuất.
    let _ = std::fs::create_dir_all(data);
    if serde_json::to_vec(&all).ok().and_then(|bytes| std::fs::write(&temp, bytes).ok()).is_some() {
        let _ = std::fs::rename(&temp, file_of(data));
    }
}

/// Các thư mục hay nhận những file cùng loại với `files`, trừ `here`, chỉ lấy thư mục còn đó.
pub fn suggest(data: &Path, files: &[PathBuf], here: &Path, now_ms: i64) -> Vec<PathBuf> {
    let exts: Vec<String> = files.iter().map(|f| ext_of(f)).collect();
    let mut scores: Vec<(String, PathBuf, f64)> = Vec::new();
    for learned in read(data).into_iter().filter(|l| exts.contains(&l.ext)) {
        let folder = PathBuf::from(&learned.folder);
        let score = f64::from(learned.count) / (1.0 + (now_ms - learned.last_ms).max(0) as f64 / HALF_MS);
        let id = key(&folder);
        match scores.iter_mut().find(|s| s.0 == id) {
            Some(known) => known.2 += score,
            None => scores.push((id, folder, score)),
        }
    }
    scores.sort_by(|a, b| b.2.total_cmp(&a.2));
    scores.into_iter().map(|s| s.1).filter(|folder| !same_place(folder, here) && folder.is_dir()).take(SHOWN).collect()
}
