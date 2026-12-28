//! Giải phóng dung lượng một ổ đĩa. Giao diện chỉ gửi ổ và loại rác, không gửi đường dẫn.

use std::path::{Path, PathBuf};

use serde::Serialize;
use sfe_core::clock::now_ms;
use sfe_core::diskclean::{self, Junk, Tally};
use sfe_core::error::SfeError;

use crate::places::drive_root;
use crate::support::blocking;

#[derive(Serialize)]
pub struct Found {
    kind: Junk,
    bytes: u64,
}

#[derive(Serialize)]
pub struct FreeSpace {
    junk: Vec<Found>,
    /// Dung lượng Thùng rác của riêng ổ này.
    bin: u64,
    /// Ổ cài Windows: có thêm phần chỉ Disk Cleanup dọn được.
    system: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Freed {
    bytes: u64,
    left: u64,
    /// Thùng rác không dọn được; phần còn lại vẫn đã xóa.
    bin_error: Option<String>,
}

/// Hai đường dẫn có cùng chữ ổ không.
fn same_drive(root: &Path, other: &Path) -> bool {
    let letter = |path: &Path| match path.to_string_lossy().as_bytes() {
        [letter, b':', ..] => Some(letter.to_ascii_uppercase()),
        _ => None,
    };
    letter(root).is_some() && letter(root) == letter(other)
}

/// `%LOCALAPPDATA%`, nếu nó nằm ở ổ này.
fn local_on(root: &Path) -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|local| local.is_absolute() && same_drive(root, local))
}

#[tauri::command]
pub async fn free_space_scan(path: String) -> Result<FreeSpace, SfeError> {
    let root = drive_root(&path)?;
    blocking(move || {
        let now = now_ms();
        let junk = local_on(&root).map_or_else(Vec::new, |local| {
            Junk::ALL.into_iter().map(|kind| Found { kind, bytes: diskclean::measure(&local, kind, now).bytes }).collect()
        });
        let bin = sfe_shell::recycle_bin_size(Some(&root)).map_or(0, |(bytes, _)| bytes);
        let system = std::env::var_os("SystemDrive").is_some_and(|drive| same_drive(&root, Path::new(&drive)));
        Ok(FreeSpace { junk, bin, system })
    })
    .await
}

/// Xóa hẳn các loại đã chọn. Giao diện đã hỏi người dùng.
#[tauri::command]
pub async fn free_space_clean(path: String, kinds: Vec<Junk>, bin: bool) -> Result<Freed, SfeError> {
    let root = drive_root(&path)?;
    blocking(move || {
        let now = now_ms();
        let mut total = Tally::default();
        if let Some(local) = local_on(&root) {
            for kind in kinds {
                let done = diskclean::clean(&local, kind, now);
                total.bytes += done.bytes;
                total.left += done.left;
            }
        }
        let mut bin_error = None;
        if bin {
            let bytes = sfe_shell::recycle_bin_size(Some(&root)).map_or(0, |(bytes, _)| bytes);
            match sfe_shell::empty_recycle_bin(Some(&root)) {
                Ok(()) => total.bytes += bytes,
                Err(e) => bin_error = Some(e.message),
            }
        }
        Ok(Freed { bytes: total.bytes, left: total.left, bin_error })
    })
    .await
}

/// Phần cần quyền quản trị (Windows Update, bản Windows cũ…) để Disk Cleanup của Windows làm.
#[tauri::command]
pub async fn free_space_system(path: String) -> Result<(), SfeError> {
    let root = drive_root(&path)?;
    blocking(move || sfe_shell::open_disk_cleanup(&root)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drives_are_compared_by_letter_only() {
        assert!(same_drive(Path::new("C:\\"), Path::new(r"c:\Users\a")));
        assert!(same_drive(Path::new("C:\\"), Path::new("C:")));
        assert!(!same_drive(Path::new("D:\\"), Path::new(r"C:\Users\a")));
        assert!(!same_drive(Path::new("C:\\"), Path::new(r"\\may\chung")));
    }
}
