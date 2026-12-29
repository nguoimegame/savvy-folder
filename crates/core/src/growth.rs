//! So dung lượng các thư mục giữa hai lần quét, để thấy chỗ nào vừa phình ra.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::path::key;
use crate::sync::lock;

/// Thư mục nhỏ hơn thế này không được nhớ, để file ảnh chụp gọn.
pub const REMEMBERED: u64 = 10 << 20;
/// Tăng ít hơn thế này không đáng kể ra.
const WORTH: u64 = 50 << 20;
/// Hai lần nhớ cách nhau ít nhất chừng này.
const APART_MS: i64 = 86_400_000;
const KEPT: usize = 8;
const SHOWN: usize = 20;
static SAVING: Mutex<()> = Mutex::new(());

/// Cỡ các thư mục lúc quét; khóa là đường dẫn tính từ gốc, gốc là chuỗi rỗng.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub taken_ms: i64,
    pub dirs: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grown {
    pub path: String,
    pub size: u64,
    pub before: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Growth {
    /// Lúc của lần quét đem ra so.
    pub since_ms: i64,
    pub items: Vec<Grown>,
}

fn file_of(data: &Path, root: &Path) -> PathBuf {
    let hash = Sha256::digest(key(root).as_bytes());
    let name: String = hash.iter().take(16).map(|b| format!("{b:02x}")).collect();
    data.join("growth").join(format!("{name}.json"))
}

/// Thư mục tăng nhiều nhất. Thư mục cha chỉ được kể khi phần lớn mức tăng không nằm ở một thư mục con.
fn grown(before: &Snapshot, now: &Snapshot) -> Vec<Grown> {
    // Windows không phân biệt hoa thường: đổi `Tai` thành `tai` không phải là thư mục mới.
    let folded: BTreeMap<String, u64> = before.dirs.iter().map(|(path, &size)| (path.to_lowercase(), size)).collect();
    let all: Vec<Grown> = now
        .dirs
        .iter()
        .filter_map(|(path, &size)| {
            let old = folded.get(&path.to_lowercase()).copied().unwrap_or(0);
            (size.saturating_sub(old) >= WORTH).then(|| Grown { path: path.clone(), size, before: old })
        })
        .collect();
    let delta = |g: &Grown| g.size - g.before;
    let mut items: Vec<Grown> = all
        .iter()
        .filter(|parent| {
            let under = |child: &&Grown| {
                child.path != parent.path && (parent.path.is_empty() || child.path.strip_prefix(&parent.path).is_some_and(|rest| rest.starts_with('\\')))
            };
            !all.iter().filter(under).any(|child| delta(child) >= delta(parent) / 5 * 4)
        })
        .cloned()
        .collect();
    items.sort_by_key(|g| std::cmp::Reverse(delta(g)));
    items.truncate(SHOWN);
    items
}

/// So lần quét `now` của `root` với lần cũ gần nhất cách đó ít nhất một ngày, rồi nhớ `now`.
/// `None`: chưa có gì đủ cũ để so.
pub fn record(data: &Path, root: &Path, now: Snapshot) -> Option<Growth> {
    // Không có APPDATA thì `data` là đường dẫn tương đối: đừng ghi vào thư mục đang đứng.
    if !data.is_absolute() {
        return None;
    }
    let _saving = lock(&SAVING);
    let file = file_of(data, root);
    let mut history: Vec<Snapshot> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    // Đồng hồ từng chạy nhanh rồi được chỉnh lại: mốc ở tương lai sẽ chặn mọi lần nhớ sau.
    history.retain(|old| old.taken_ms <= now.taken_ms);
    let found = history
        .iter()
        .rev()
        .find(|old| now.taken_ms - old.taken_ms >= APART_MS)
        .map(|old| Growth { since_ms: old.taken_ms, items: grown(old, &now) });
    if history.last().is_none_or(|last| now.taken_ms - last.taken_ms >= APART_MS) {
        history.push(now);
        let extra = history.len().saturating_sub(KEPT);
        history.drain(..extra);
        // Ghi không được thì chỉ là lần sau không có gì để so.
        if let (Some(dir), Ok(bytes)) = (file.parent(), serde_json::to_vec(&history)) {
            let _ = std::fs::create_dir_all(dir);
            let temp = file.with_extension(format!("{}.tmp", std::process::id()));
            if std::fs::write(&temp, bytes).is_ok() {
                if std::fs::rename(&temp, &file).is_err() {
                    let _ = std::fs::remove_file(&temp);
                }
            }
        }
    }
    found
}
