//! Danh sách ổ đĩa trên máy và dung lượng trống.

use serde::Serialize;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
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
const SEM_FAILCRITICALERRORS: u32 = 0x0001;

#[derive(Debug, Clone, Serialize)]
pub struct Drive {
    pub path: String,
    pub free: Option<u64>,
    pub total: Option<u64>,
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

pub fn drives() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    let _mode = ErrorMode::suppress_dialogs();
    let mut out = Vec::new();
    for bit in 0u8..26 {
        if mask & (1u32 << bit) == 0 {
            continue;
        }
        let letter = b'A' + bit;
        let root = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        // Không hỏi dung lượng ổ mạng hay ổ đĩa quang vì có thể đứng chờ rất lâu.
        let (free, total) = if matches!(kind, DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_RAMDISK) {
            let (mut avail, mut cap) = (0u64, 0u64);
            let ok = unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut cap, std::ptr::null_mut()) };
            if ok != 0 { (Some(avail), Some(cap)) } else { (None, None) }
        } else {
            (None, None)
        };
        out.push(Drive { path: format!("{}:\\", letter as char), free, total });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
