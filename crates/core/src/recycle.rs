//! Reads the Recycle Bin: each item consists of a `$R…` file (data) and a `$I…` file storing
//! the original path and deletion time.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::clock::unix_ms;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trashed {
    /// Path to `$R…`, used for restoring.
    pub id: String,
    pub name: String,
    /// Original folder before deletion.
    pub from: String,
    pub deleted_ms: i64,
    pub size: u64,
    pub folder: bool,
}

/// Contents of a `$I` file: version 2 (Windows 10 and later) or version 1.
fn parse(data: &[u8]) -> Option<(u64, i64, PathBuf)> {
    let number = |at: usize| Some(u64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?));
    let (version, size, deleted) = (number(0)?, number(8)?, number(16)?);
    let text = match version {
        2 => {
            let chars = u32::from_le_bytes(data.get(24..28)?.try_into().ok()?) as usize;
            data.get(28..28usize.checked_add(chars.checked_mul(2)?)?)?
        }
        1 => data.get(24..)?,
        _ => return None,
    };
    let wide: Vec<u16> = text.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    Some((size, unix_ms(deleted), PathBuf::from(OsString::from_wide(&wide))))
}

/// Items in one user's Recycle Bin folder.
pub fn read_bin(dir: &Path) -> Vec<Trashed> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .filter_map(|entry| {
            let info = entry.ok()?.path();
            let rest = info.file_name()?.to_str()?.strip_prefix("$I")?.to_owned();
            let data = info.with_file_name(format!("$R{rest}"));
            let meta = data.symlink_metadata().ok()?;
            let (size, deleted_ms, original) = parse(&std::fs::read(&info).ok()?)?;
            Some(Trashed {
                id: data.to_string_lossy().into_owned(),
                name: original.file_name()?.to_string_lossy().into_owned(),
                from: original.parent()?.to_string_lossy().into_owned(),
                deleted_ms,
                size,
                folder: meta.is_dir(),
            })
        })
        .collect()
}

/// Recycle Bin across all drives; other users' folders are unreadable on Windows and skipped
/// automatically. Most recently deleted items come first.
pub fn list() -> Vec<Trashed> {
    let mut items: Vec<Trashed> = crate::places::drives()
        .into_iter()
        .filter_map(|drive| std::fs::read_dir(Path::new(&drive.path).join("$Recycle.Bin")).ok())
        .flatten()
        .filter_map(Result::ok)
        .flat_map(|user| read_bin(&user.path()))
        .collect();
    items.sort_by_key(|item| std::cmp::Reverse(item.deleted_ms));
    items
}
