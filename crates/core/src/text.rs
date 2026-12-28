//! Sắp xếp theo kiểu Windows tiếng Việt và so khớp không dấu.

use std::ffi::c_void;
use std::path::Path;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LCMapStringEx(
        locale: *const u16,
        flags: u32,
        src: *const u16,
        src_len: i32,
        dest: *mut u8,
        dest_len: i32,
        version: *const c_void,
        reserved: *const c_void,
        sort_handle: isize,
    ) -> i32;
}

const NORM_IGNORECASE: u32 = 0x0000_0001;
const SORT_DIGITSASNUMBERS: u32 = 0x0000_0008;
const LCMAP_SORTKEY: u32 = 0x0000_0400;
const LOCALE: [u16; 6] = [b'v' as u16, b'i' as u16, b'-' as u16, b'V' as u16, b'N' as u16, 0];

/// Khóa sắp xếp: so byte là ra đúng thứ tự "file2 trước file10".
pub fn sort_key(name: &[u16]) -> Box<[u8]> {
    let mut key = Vec::new();
    push_sort_key(name, &mut key);
    key.into_boxed_slice()
}

/// Nối khóa sắp xếp của tên này vào cuối `out`.
pub(crate) fn push_sort_key(name: &[u16], out: &mut Vec<u8>) {
    if name.is_empty() {
        return;
    }
    let flags = LCMAP_SORTKEY | SORT_DIGITSASNUMBERS | NORM_IGNORECASE;
    let len = name.len() as i32;
    let call = |dest: *mut u8, dest_len: i32| unsafe {
        LCMapStringEx(
            LOCALE.as_ptr(),
            flags,
            name.as_ptr(),
            len,
            dest,
            dest_len,
            std::ptr::null(),
            std::ptr::null(),
            0,
        )
    };
    let start = out.len();
    // Thường là đủ; không đủ thì hỏi Windows cần bao nhiêu.
    let guess = name.len() * 4 + 32;
    out.resize(start + guess, 0);
    let mut size = call(out[start..].as_mut_ptr(), guess as i32);
    if size <= 0 {
        size = call(std::ptr::null_mut(), 0).max(0);
        out.resize(start + size as usize, 0);
        size = call(out[start..].as_mut_ptr(), size).max(0);
    }
    out.truncate(start + size as usize);
}

/// Đuôi file viết thường, không có dấu chấm; rỗng khi không có.
pub fn extension(name: impl AsRef<Path>) -> String {
    name.as_ref().extension().map(|ext| ext.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Bỏ dấu và hoa thường, để "hop dong" khớp "Hợp đồng".
pub fn fold(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| if c == 'đ' || c == 'Đ' { 'd' } else { c })
        .flat_map(char::to_lowercase)
        .collect()
}
