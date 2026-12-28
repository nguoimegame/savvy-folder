//! Hằng số và chuyển đổi từ API của Windows.

use std::ffi::c_void;
use std::ptr::null;

pub(crate) const ATTR_HIDDEN: u32 = 0x2;
pub(crate) const ATTR_DIRECTORY: u32 = 0x10;
pub(crate) const ATTR_REPARSE_POINT: u32 = 0x400;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLogicalDrives() -> u32;
    fn CompareStringOrdinal(a: *const u16, a_len: i32, b: *const u16, b_len: i32, ignore_case: i32) -> i32;
    fn GetCurrentThread() -> isize;
    fn SetThreadPriority(thread: isize, priority: i32) -> i32;
    fn FileTimeToSystemTime(filetime: *const u64, out: *mut SystemTime) -> i32;
    fn SystemTimeToFileTime(time: *const SystemTime, out: *mut u64) -> i32;
    fn SystemTimeToTzSpecificLocalTimeEx(zone: *const c_void, utc: *const SystemTime, local: *mut SystemTime) -> i32;
    fn TzSpecificLocalTimeToSystemTimeEx(zone: *const c_void, local: *const SystemTime, utc: *mut SystemTime) -> i32;
}

/// `SYSTEMTIME` của Windows.
#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    weekday: u16,
    day: u16,
    /// Giờ, phút, giây, mili giây.
    clock: [u16; 4],
}

const CSTR_EQUAL: i32 = 2;
const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;

/// Hai tên có trùng nhau theo cách Windows so tên file (không phân biệt hoa thường) không.
pub(crate) fn same_name_ignoring_case(a: &[u16], b: &[u16]) -> bool {
    unsafe { CompareStringOrdinal(a.as_ptr(), a.len() as i32, b.as_ptr(), b.len() as i32, 1) == CSTR_EQUAL }
}

/// Mỗi bit là một chữ ổ đĩa đang có (bit 0 là A). Rẻ, không chạm vào ổ.
pub fn drive_mask() -> u32 {
    unsafe { GetLogicalDrives() }
}

/// Junction hay symlink: đi theo là ra ngoài cây đang làm.
pub(crate) fn is_link(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_type().is_symlink() || meta.is_dir() && meta.file_attributes() & ATTR_REPARSE_POINT != 0
}

/// Luồng chạy nền nhường CPU cho giao diện. Không hạ được thì thôi.
pub(crate) fn lower_thread_priority() {
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

/// Đổi FILETIME (100 ns từ năm 1601) sang mili giây Unix.
pub(crate) fn unix_ms(filetime: u64) -> i64 {
    (filetime / 10_000) as i64 - 11_644_473_600_000
}

/// 0 giờ của ngày này theo giờ máy (mili giây Unix). `None` nếu không có ngày đó.
pub(crate) fn local_midnight_ms(year: i32, month: u32, day: u32) -> Option<i64> {
    let part = |n: u32| u16::try_from(n).ok();
    let local = SystemTime {
        year: u16::try_from(year).ok()?,
        month: part(month)?,
        day: part(day)?,
        ..SystemTime::default()
    };
    let (mut utc, mut filetime) = (SystemTime::default(), 0);
    let ok = unsafe {
        // Kiểm tra ngày trước: bước đổi múi giờ có thể nhận cả ngày 30/2.
        SystemTimeToFileTime(&local, &mut filetime) != 0
            && TzSpecificLocalTimeToSystemTimeEx(null(), &local, &mut utc) != 0
            && SystemTimeToFileTime(&utc, &mut filetime) != 0
    };
    ok.then(|| unix_ms(filetime))
}

/// Năm, tháng, ngày theo giờ máy.
pub(crate) fn local_date(ms: i64) -> (i32, u32, u32) {
    let [year, month, day, ..] = local_parts(ms);
    (i32::from(year), u32::from(month), u32::from(day))
}

/// Năm, tháng, ngày, giờ, phút, giây theo giờ máy.
pub(crate) fn local_parts(ms: i64) -> [u16; 6] {
    let filetime = (ms.saturating_add(11_644_473_600_000).max(0) as u64).saturating_mul(10_000);
    let (mut utc, mut local) = (SystemTime::default(), SystemTime::default());
    unsafe {
        FileTimeToSystemTime(&filetime, &mut utc);
        SystemTimeToTzSpecificLocalTimeEx(null(), &utc, &mut local);
    }
    [local.year, local.month, local.day, local.clock[0], local.clock[1], local.clock[2]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_ms_converts_filetime() {
        assert_eq!(unix_ms(116_444_736_000_000_000), 0);
        assert_eq!(unix_ms(0), -11_644_473_600_000);
        assert_eq!(unix_ms(125_963_012_960_000_000), 951_827_696_000);
    }
}
