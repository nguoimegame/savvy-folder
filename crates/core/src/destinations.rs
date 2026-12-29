//! Nhớ file loại nào hay được chuyển đi đâu, để đề xuất nơi chuyển.

use std::collections::{BTreeMap, HashSet};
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
/// Chuyển từ chừng này đợt mới gọi là thói quen; một đợt có thể nhiều file.
const HABIT_TIMES: u32 = 3;
const HABIT_AGE_MS: i64 = 90 * 86_400_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Learned {
    ext: String,
    folder: String,
    count: u32,
    last_ms: i64,
    /// Thư mục cũ của file. Trống: bản app trước chưa ghi, hay nguồn là ổ mạng.
    #[serde(default)]
    from: String,
    /// Số đợt chuyển.
    #[serde(default)]
    times: u32,
    /// Người dùng không muốn được gợi ý luật cho việc này.
    #[serde(default)]
    declined: bool,
}

/// Loại file hay được chuyển từ một thư mục tới cùng một chỗ.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Habit {
    /// Các đuôi file, viết thường, không có dấu chấm.
    pub exts: Vec<String>,
    pub dest: String,
    pub files: u32,
    pub times: u32,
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

fn write(data: &Path, all: &[Learned]) {
    let temp = data.join(format!("moves.{}.tmp", std::process::id()));
    // Ghi không được thì chỉ là lần sau thiếu một đề xuất.
    let _ = std::fs::create_dir_all(data);
    if serde_json::to_vec(all).ok().and_then(|bytes| std::fs::write(&temp, bytes).ok()).is_some() {
        let _ = std::fs::rename(&temp, file_of(data));
    }
}

/// Ổ mạng, kể cả ổ mạng gắn chữ cái, không nhớ và không hỏi: máy chủ mất thì menu phải chờ.
fn local(folder: &Path) -> bool {
    matches!(folder.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) if places::is_local(letter)))
}

fn ext_of(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Mở rộng tên ngắn kiểu `PROGRA~1`: lịch sử ghi tên dài, còn thư mục đang đứng có thể viết ngắn.
fn full(path: &Path) -> PathBuf {
    long(path).unwrap_or_else(|| path.to_path_buf())
}

/// Ghi các file vừa chuyển, mỗi mục là đường dẫn cũ và mới. Đổi tên tại chỗ không tính; ổ mạng
/// không nhớ, vì kiểm tra nó còn đó không có thể đứng chờ.
pub fn record(data: &Path, moved: &[(PathBuf, PathBuf)], now_ms: i64) {
    let text = |p: &Path| p.to_string_lossy().into_owned();
    // Khóa không kể hoa thường, kèm cách viết để lưu và số file.
    let mut found: BTreeMap<(String, String, String), (String, String, u32)> = BTreeMap::new();
    for (from, to) in moved {
        let (Some(source), Some(folder)) = (from.parent(), to.parent()) else { continue };
        let ext = ext_of(from);
        // File không đuôi không nói được gì về loại của nó.
        if ext.is_empty() || !local(folder) || same_place(source, folder) {
            continue;
        }
        let source = if local(source) { text(&full(source)) } else { String::new() };
        found.entry((ext, key(Path::new(&source)), key(folder))).or_insert_with(|| (source, text(folder), 0)).2 += 1;
    }
    // Không có APPDATA thì `data` là đường dẫn tương đối: đừng ghi vào thư mục đang đứng.
    if found.is_empty() || !data.is_absolute() {
        return;
    }
    let _saving = lock(&SAVING);
    let Some(mut all) = read(data) else { return };
    for ((ext, from_key, folder_key), (from, folder, files)) in found {
        match all.iter_mut().find(|l| l.ext == ext && key(Path::new(&l.folder)) == folder_key && key(Path::new(&l.from)) == from_key) {
            Some(known) => {
                known.count += files;
                known.times += 1;
                known.last_ms = now_ms;
            }
            None => all.push(Learned { ext, folder, count: files, last_ms: now_ms, from, times: 1, declined: false }),
        }
    }
    all.sort_by_key(|l| std::cmp::Reverse(l.last_ms));
    all.truncate(KEPT);
    write(data, &all);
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
    let here = full(here);
    scores.into_iter().map(|s| s.1).filter(|folder| local(folder) && folder.is_dir() && !same_place(&full(folder), &here)).take(SHOWN).collect()
}

/// Những việc chuyển file từ `here` đã lặp lại đủ để đáng có một luật, chỗ hay dùng nhất trước.
/// `covered`: đuôi file đã có luật lo.
pub fn habits(data: &Path, here: &Path, now_ms: i64, covered: impl Fn(&str) -> bool) -> Vec<Habit> {
    if !data.is_absolute() {
        return Vec::new();
    }
    let here = key(&full(here));
    let mine: Vec<Learned> = read(data).unwrap_or_default().into_iter().filter(|l| !l.from.is_empty() && key(Path::new(&l.from)) == here).collect();
    let mut found: Vec<Habit> = Vec::new();
    for learned in mine.iter().filter(|l| !l.declined && l.times >= HABIT_TIMES && now_ms - l.last_ms <= HABIT_AGE_MS) {
        // Luật ngăn các đuôi bằng dấu cách, phẩy: `a.pdf cũ` sẽ thành luật cho mọi file PDF.
        if !learned.ext.chars().all(char::is_alphanumeric) || covered(&learned.ext) {
            continue;
        }
        // Cùng loại mà đi nhiều nơi thì đuôi file không nói lên được nó nên ở đâu.
        let all: u32 = mine.iter().filter(|l| l.ext == learned.ext).map(|l| l.count).sum();
        let folder = Path::new(&learned.folder);
        if u64::from(learned.count) * 4 < u64::from(all) * 3 || !local(folder) || !folder.is_dir() {
            continue;
        }
        match found.iter_mut().find(|h| same_place(Path::new(&h.dest), folder)) {
            Some(habit) => {
                habit.exts.push(learned.ext.clone());
                habit.files += learned.count;
                habit.times = habit.times.max(learned.times);
            }
            None => found.push(Habit { exts: vec![learned.ext.clone()], dest: learned.folder.clone(), files: learned.count, times: learned.times }),
        }
    }
    found.iter_mut().for_each(|h| h.exts.sort());
    found.sort_by_key(|h| std::cmp::Reverse((h.times, h.files)));
    found
}

/// Không gợi ý luật cho việc này nữa.
pub fn decline(data: &Path, here: &Path, dest: &Path, exts: &[String]) {
    if !data.is_absolute() {
        return;
    }
    let _saving = lock(&SAVING);
    let Some(mut all) = read(data) else { return };
    let here = full(here);
    for learned in all.iter_mut().filter(|l| exts.contains(&l.ext) && same_place(Path::new(&l.from), &here) && same_place(Path::new(&l.folder), dest)) {
        learned.declined = true;
    }
    write(data, &all);
}
