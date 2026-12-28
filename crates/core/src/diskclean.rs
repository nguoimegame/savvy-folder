//! Rác Windows và các app để lại trên ổ đĩa, xóa được mà không cần quyền quản trị.
//!
//! Đo và xóa dùng chung `sweep`, nên số báo ra là số sẽ xóa. Xóa ở đây là xóa hẳn.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::attributes::is_link;
use crate::clock::{modified_ms, unix_ms};
use crate::path::exact;

/// File tạm mới hơn chừng này có thể còn được dùng. Disk Cleanup của Windows cũng để 7 ngày.
pub const TEMP_KEEP_MS: i64 = 7 * 24 * 3600 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Junk {
    Temp,
    Thumbnails,
    Shaders,
    Internet,
    Reports,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    pub bytes: u64,
    pub files: u64,
    /// File không xóa được, thường vì đang có app dùng.
    pub left: u64,
}

impl Junk {
    pub const ALL: [Junk; 5] = [Junk::Temp, Junk::Thumbnails, Junk::Shaders, Junk::Internet, Junk::Reports];

    /// Các thư mục chứa loại rác này, dưới `%LOCALAPPDATA%`.
    fn places(self) -> &'static [&'static str] {
        match self {
            Junk::Temp => &["Temp"],
            Junk::Thumbnails => &[r"Microsoft\Windows\Explorer"],
            Junk::Shaders => &["D3DSCache"],
            // Các thư mục cạnh `IE` giữ file đính kèm đang mở của Outlook và Word.
            Junk::Internet => &[r"Microsoft\Windows\INetCache\IE"],
            Junk::Reports => &[r"Microsoft\Windows\WER", "CrashDumps"],
        }
    }

    /// Chỉ lấy file nằm ngay trong thư mục và có tên dạng này.
    fn only(self) -> Option<fn(&str) -> bool> {
        match self {
            Junk::Thumbnails => Some(|name| name.starts_with("thumbcache_") && name.ends_with(".db")),
            _ => None,
        }
    }

    fn keep_ms(self) -> i64 {
        if self == Junk::Temp { TEMP_KEEP_MS } else { 0 }
    }
}

/// Đếm loại rác `junk` dưới `local` (`%LOCALAPPDATA%`), không đổi gì.
pub fn measure(local: &Path, junk: Junk, now_ms: i64) -> Tally {
    all_places(local, junk, now_ms, false)
}

/// Xóa hẳn loại rác `junk`. Trả về phần đã xóa được.
pub fn clean(local: &Path, junk: Junk, now_ms: i64) -> Tally {
    all_places(local, junk, now_ms, true)
}

fn all_places(local: &Path, junk: Junk, now_ms: i64, delete: bool) -> Tally {
    let mut tally = Tally::default();
    for place in junk.places() {
        sweep(&local.join(place), junk, now_ms, delete, &mut tally);
    }
    tally
}

fn sweep(root: &Path, junk: Junk, now_ms: i64, delete: bool, tally: &mut Tally) {
    // Thư mục đã được chuyển đi bằng junction thì đồ bên trong nằm ở chỗ khác.
    if !root.symlink_metadata().is_ok_and(|meta| meta.is_dir() && !is_link(&meta)) {
        return;
    }
    let old = |meta: &std::fs::Metadata| {
        use std::os::windows::fs::MetadataExt;
        // File giải nén ra giữ ngày sửa cũ, nên phải xét cả ngày tạo.
        let newest = modified_ms(meta).max(unix_ms(meta.creation_time()));
        junk.keep_ms() == 0 || now_ms - newest > junk.keep_ms()
    };
    let mut pending = vec![exact(root)];
    // Thư mục cha luôn đứng trước thư mục con, nên xóa ngược từ cuối.
    let mut folders: Vec<PathBuf> = Vec::new();
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if is_link(&meta) {
                continue;
            }
            let path = exact(&entry.path());
            if meta.is_dir() {
                if junk.only().is_none() {
                    // Xét tuổi trước khi xóa đồ bên trong, vì xóa sẽ đổi ngày sửa của thư mục.
                    if old(&meta) {
                        folders.push(path.clone());
                    }
                    pending.push(path);
                }
                continue;
            }
            let wanted = junk.only().is_none_or(|only| only(&entry.file_name().to_string_lossy().to_lowercase()));
            if !wanted || !old(&meta) {
                continue;
            }
            if delete && std::fs::remove_file(&path).is_err() {
                tally.left += 1;
                continue;
            }
            tally.bytes += meta.len();
            tally.files += 1;
        }
    }
    if delete {
        for folder in folders.iter().rev() {
            // Còn đồ bên trong thì Windows từ chối, đúng ý.
            let _ = std::fs::remove_dir(folder);
        }
    }
}
