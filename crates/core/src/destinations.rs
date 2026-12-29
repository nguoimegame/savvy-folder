//! Nhớ file loại nào hay được chuyển đi đâu, để đề xuất nơi chuyển.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::path::{key, long, same_place};
use crate::places;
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

/// `None`: có file mà đọc không được (đang bị giữ), đừng ghi đè lịch sử.
fn read(data: &Path) -> Option<Vec<Learned>> {
    match std::fs::read(file_of(data)) {
        Ok(bytes) => Some(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Vec::new()),
        Err(_) => None,
    }
}

/// Ổ mạng, kể cả ổ mạng gắn chữ cái, không nhớ và không hỏi: máy chủ mất thì menu phải chờ.
fn local(folder: &Path) -> bool {
    matches!(folder.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) if places::is_local(letter)))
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
            let ext = ext_of(from);
            // File không đuôi không nói được gì về loại của nó.
            (!ext.is_empty() && local(folder) && from.parent().is_some_and(|parent| !same_place(parent, folder))).then_some((ext, folder))
        })
        .collect();
    // Không có APPDATA thì `data` là đường dẫn tương đối: đừng ghi vào thư mục đang đứng.
    if found.is_empty() || !data.is_absolute() {
        return;
    }
    let _saving = lock(&SAVING);
    let Some(mut all) = read(data) else { return };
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
    if !data.is_absolute() {
        return Vec::new();
    }
    let exts: HashSet<String> = files.iter().map(|f| ext_of(f)).filter(|e| !e.is_empty()).collect();
    let mut scores: Vec<(String, PathBuf, f64)> = Vec::new();
    for learned in read(data).unwrap_or_default().into_iter().filter(|l| exts.contains(&l.ext)) {
        let folder = PathBuf::from(&learned.folder);
        let score = f64::from(learned.count) / (1.0 + (now_ms - learned.last_ms).max(0) as f64 / HALF_MS);
        let id = key(&folder);
        match scores.iter_mut().find(|s| s.0 == id) {
            Some(known) => known.2 += score,
            None => scores.push((id, folder, score)),
        }
    }
    scores.sort_by(|a, b| b.2.total_cmp(&a.2));
    // Mở rộng tên ngắn kiểu `PROGRA~1` để không đề xuất chính thư mục đang đứng.
    let full = |p: &Path| long(p).unwrap_or_else(|| p.to_path_buf());
    let here = full(here);
    scores.into_iter().map(|s| s.1).filter(|folder| local(folder) && folder.is_dir() && !same_place(&full(folder), &here)).take(SHOWN).collect()
}
