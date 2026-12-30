//! Vietnamese Windows-style sorting and accent-insensitive matching.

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

/// Sort key: byte comparison yields natural order ("file2 before file10").
pub fn sort_key(name: &[u16]) -> Box<[u8]> {
    let mut key = Vec::new();
    push_sort_key(name, &mut key);
    key.into_boxed_slice()
}

/// Appends the sort key for this name to `out`.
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
    // Usually large enough; if not, ask Windows for the required size.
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

/// Lowercase file extension without the leading dot; empty if none.
pub fn extension(name: impl AsRef<Path>) -> String {
    name.as_ref().extension().map(|ext| ext.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Strips accents and folds case so "hop dong" matches "Hợp đồng".
pub fn fold(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| if c == 'đ' || c == 'Đ' { 'd' } else { c })
        .flat_map(char::to_lowercase)
        .collect()
}
