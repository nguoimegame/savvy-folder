//! Dọn sạch Thùng rác.

use sfe_core::error::{ErrorCode, SfeError};
use windows::Win32::UI::Shell::{SHERB_NOCONFIRMATION, SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::core::PCWSTR;

/// Xóa vĩnh viễn mọi thứ trong Thùng rác của mọi ổ. App phải hỏi người dùng trước.
pub fn empty_recycle_bin() -> Result<(), SfeError> {
    let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    // Thùng rác trống thì lệnh dọn trả lỗi, nên hỏi trước.
    if unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) }.is_ok() && { info.i64NumItems } == 0 {
        return Ok(());
    }
    unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION) }
        .map_err(|e| SfeError::new(ErrorCode::Io, format!("Không dọn được Thùng rác: {}", e.message())))
}
