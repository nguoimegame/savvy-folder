//! Sắp xếp theo kiểu Windows tiếng Việt và so khớp không dấu.

use std::ffi::c_void;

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
    if name.is_empty() {
        return Box::default();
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
    let size = call(std::ptr::null_mut(), 0);
    let mut key = vec![0u8; size.max(0) as usize];
    call(key.as_mut_ptr(), size);
    key.into_boxed_slice()
}

/// Bỏ dấu và hoa thường, để "hop dong" khớp "Hợp đồng".
pub fn fold(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| if c == 'đ' || c == 'Đ' { 'd' } else { c })
        .flat_map(char::to_lowercase)
        .collect()
}
