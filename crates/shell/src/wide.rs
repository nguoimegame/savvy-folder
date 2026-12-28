//! Đường dẫn đi giữa hai tiến trình và vào Win32 dưới dạng mã UTF-16, để tên lạ không bị hỏng.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

pub fn encode(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().collect()
}

/// Có số 0 ở cuối, cho các hàm Win32 nhận con trỏ.
pub fn encode_z(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// Cho Shell: nó chỉ nhận dấu gạch ngược.
pub fn encode_shell(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().map(|c| if c == u16::from(b'/') { u16::from(b'\\') } else { c }).chain([0]).collect()
}

pub fn decode(text: &[u16]) -> PathBuf {
    PathBuf::from(OsString::from_wide(text))
}

/// Chuỗi Win32 ghi vào bộ đệm có sẵn: chỉ lấy tới số 0 đầu tiên.
pub fn decode_z(text: &[u16]) -> PathBuf {
    let len = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    decode(&text[..len])
}
