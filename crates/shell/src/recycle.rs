//! Đo và dọn Thùng rác, và mở Disk Cleanup của Windows.

use std::path::Path;

use sfe_core::error::{ErrorCode, SfeError};
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, SHERB_NOCONFIRMATION, SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW,
    ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HRESULT, PCWSTR, w};

use crate::paths::apartment;
use crate::wide::encode_z;

/// Dung lượng và số mục trong Thùng rác của ổ `root` (`C:\`); `None` là mọi ổ.
/// Không hỏi được, ví dụ ổ mạng, thì `None`.
pub fn recycle_bin_size(root: Option<&Path>) -> Option<(u64, u64)> {
    let root = root.map(encode_z);
    apartment(move || {
        let root = root.as_ref().map_or(PCWSTR::null(), |r| PCWSTR(r.as_ptr()));
        let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        unsafe { SHQueryRecycleBinW(root, &mut info) }.ok()?;
        Some((info.i64Size.max(0) as u64, info.i64NumItems.max(0) as u64))
    })
}

/// Xóa vĩnh viễn mọi thứ trong Thùng rác của ổ `root`; `None` là mọi ổ. App phải hỏi người dùng trước.
pub fn empty_recycle_bin(root: Option<&Path>) -> Result<(), SfeError> {
    // Thùng rác trống thì lệnh dọn trả lỗi, nên hỏi trước.
    if recycle_bin_size(root).is_some_and(|(_, items)| items == 0) {
        return Ok(());
    }
    let root = root.map(encode_z);
    apartment(move || {
        let root = root.as_ref().map_or(PCWSTR::null(), |r| PCWSTR(r.as_ptr()));
        unsafe { SHEmptyRecycleBinW(None, root, SHERB_NOCONFIRMATION) }
            .map_err(|e| SfeError::new(ErrorCode::Io, format!("Không dọn được Thùng rác: {}", e.message())))
    })
}

/// Mở Disk Cleanup bằng quyền quản trị, để thấy cả file hệ thống. Người dùng từ chối quyền thì thôi.
pub fn open_disk_cleanup(root: &Path) -> Result<(), SfeError> {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let exe = encode_z(&Path::new(&windows).join(r"System32\cleanmgr.exe"));
    let drive = root.to_string_lossy();
    let args = encode_z(Path::new(&format!("/d {}", drive.trim_end_matches('\\'))));
    apartment(move || {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(exe.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        match unsafe { ShellExecuteExW(&mut info) } {
            Err(e) if e.code() != HRESULT::from_win32(ERROR_CANCELLED.0) => {
                Err(SfeError::new(ErrorCode::Io, format!("Không mở được Disk Cleanup của Windows: {}", e.message())))
            }
            _ => Ok(()),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bin_of_one_drive_is_not_larger_than_all_of_them() {
        let system = format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()));
        let one = recycle_bin_size(Some(Path::new(&system))).unwrap();
        let all = recycle_bin_size(None).unwrap();
        assert!(one.1 <= all.1, "{one:?} {all:?}");
    }
}
