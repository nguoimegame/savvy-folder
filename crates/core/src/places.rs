//! Danh sách ổ đĩa trên máy và dung lượng trống.

use crate::attributes::{ATTR_DIRECTORY, ATTR_HIDDEN};
use crate::error::SfeError;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

use serde::Serialize;

use crate::path::exact;
use crate::text::{fold, sort_key};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn SetVolumeLabelW(root: *const u16, label: *const u16) -> i32;
    fn GetDiskFreeSpaceExW(
        dir: *const u16,
        available: *mut u64,
        total: *mut u64,
        free: *mut u64,
    ) -> i32;
    fn SetThreadErrorMode(new_mode: u32, old_mode: *mut u32) -> i32;
}

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const DRIVE_RAMDISK: u32 = 6;
const DRIVE_REMOTE: u32 = 4;
const SEM_FAILCRITICALERRORS: u32 = 0x0001;

#[derive(Debug, Clone, Serialize)]
pub struct Drive {
    pub path: String,
    pub free: Option<u64>,
    pub total: Option<u64>,
    /// USB, thẻ nhớ, ổ đĩa quang: đẩy ra được.
    pub removable: bool,
}

/// Đổi nhãn ổ đĩa. Ổ cứng thường cần quyền quản trị.
pub fn set_label(root: &std::path::Path, label: &str) -> Result<(), SfeError> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (root, label) = (wide(root.as_os_str()), wide(label.as_ref()));
    if unsafe { SetVolumeLabelW(root.as_ptr(), label.as_ptr()) } == 0 {
        return Err(SfeError::from_io(&std::io::Error::last_os_error()));
    }
    Ok(())
}

/// Tạm tắt hộp thoại "insert disk" khi hỏi dung lượng ổ tháo lắp.
struct ErrorMode {
    previous: u32,
    active: bool,
}

impl ErrorMode {
    fn suppress_dialogs() -> Self {
        let mut previous = 0;
        let active = unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, &mut previous) } != 0;
        Self { previous, active }
    }
}

impl Drop for ErrorMode {
    fn drop(&mut self) {
        if self.active {
            let mut ignored = 0;
            unsafe {
                SetThreadErrorMode(self.previous, &mut ignored);
            }
        }
    }
}

/// Chỗ trống và tổng dung lượng của một ổ.
fn space(root: [u16; 4]) -> (Option<u64>, Option<u64>) {
    let (mut avail, mut cap) = (0u64, 0u64);
    let ok = unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut cap, std::ptr::null_mut()) };
    if ok != 0 { (Some(avail), Some(cap)) } else { (None, None) }
}

/// Ổ cố định hay tháo được; hỏi thư mục trên đó không phải chờ mạng hay đĩa quang.
pub(crate) fn is_local(letter: u8) -> bool {
    let root = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_RAMDISK)
}

/// Ổ mang chữ cái này. Chỉ hỏi đúng ổ đó, không đánh thức các ổ khác.
pub(crate) fn drive(letter: u8) -> Drive {
    let letter = letter.to_ascii_uppercase();
    let _mode = ErrorMode::suppress_dialogs();
    let root = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
    // Không hỏi dung lượng ổ đĩa quang vì có thể đứng chờ rất lâu; ổ mạng thì chỉ chờ một lúc.
    let (free, total) = if matches!(kind, DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_RAMDISK) {
        space(root)
    } else if kind == DRIVE_REMOTE {
        // Máy chủ mất kết nối có thể giữ lệnh hỏi hàng chục giây.
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(space(root)));
        rx.recv_timeout(std::time::Duration::from_secs(1)).unwrap_or((None, None))
    } else {
        (None, None)
    };
    // 2: tháo lắp, 5: ổ quang.
    let removable = matches!(kind, DRIVE_REMOVABLE | 5);
    Drive { path: format!("{}:\\", letter as char), free, total, removable }
}

pub fn drives() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    (0u8..26).filter(|bit| mask & (1u32 << bit) != 0).map(|bit| drive(b'A' + bit)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_drive_can_be_asked_alone() {
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).as_bytes()[0];
        let one = drive(system.to_ascii_lowercase());
        let listed = drives().into_iter().find(|d| d.path == one.path).unwrap();
        assert!(one.total.is_some() && one.free.is_some());
        assert_eq!(one.total, listed.total);
    }

    #[test]
    fn lists_system_drive_with_space() {
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        let expected = format!("{}\\", system.trim_end_matches('\\'));
        let list = drives();
        let drive = list
            .iter()
            .find(|d| d.path.eq_ignore_ascii_case(&expected))
            .unwrap_or_else(|| panic!("không thấy ổ {expected} trong {list:?}"));
        assert!(drive.total.is_some_and(|t| t > 0), "{drive:?}");
        assert!(drive.free.is_some_and(|f| f <= drive.total.unwrap()), "{drive:?}");
    }
}

/// Tên các thư mục con của `dir` bắt đầu bằng `prefix`, xếp như Danh sách. Đọc lỗi thì không có gì.
/// Thư mục ẩn chỉ hiện khi `show_hidden`, hoặc người dùng đã gõ dấu chấm đầu tên.
pub fn subfolders(dir: &Path, prefix: &str, show_hidden: bool, limit: usize) -> Vec<String> {
    let needle = fold(prefix);
    let hidden_too = show_hidden || prefix.starts_with('.');
    let Ok(entries) = std::fs::read_dir(exact(dir)) else { return Vec::new() };
    let mut found: Vec<(Box<[u8]>, String)> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let attributes = entry.metadata().ok()?.file_attributes();
            if attributes & ATTR_DIRECTORY == 0 || (!hidden_too && attributes & ATTR_HIDDEN != 0) {
                return None;
            }
            let name = entry.file_name();
            let wide: Vec<u16> = name.encode_wide().collect();
            let name = name.to_string_lossy().into_owned();
            fold(&name).starts_with(&needle).then(|| (sort_key(&wide), name))
        })
        .collect();
    found.sort_unstable();
    found.truncate(limit);
    found.into_iter().map(|(_, name)| name).collect()
}
