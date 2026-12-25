//! Hằng số và chuyển đổi từ API của Windows.

pub(crate) const ATTR_HIDDEN: u32 = 0x2;
pub(crate) const ATTR_DIRECTORY: u32 = 0x10;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CompareStringOrdinal(a: *const u16, a_len: i32, b: *const u16, b_len: i32, ignore_case: i32) -> i32;
    fn GetCurrentThread() -> isize;
    fn SetThreadPriority(thread: isize, priority: i32) -> i32;
}

const CSTR_EQUAL: i32 = 2;
const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;

/// Hai tên có trùng nhau theo cách Windows so tên file (không phân biệt hoa thường) không.
pub(crate) fn same_name_ignoring_case(a: &[u16], b: &[u16]) -> bool {
    unsafe { CompareStringOrdinal(a.as_ptr(), a.len() as i32, b.as_ptr(), b.len() as i32, 1) == CSTR_EQUAL }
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
