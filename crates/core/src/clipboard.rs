//! Files on the clipboard, in the same format as File Explorer: `CF_HDROP` and
//! `Preferred DropEffect`.

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

use crate::error::{ErrorCode, SfeError};

#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: isize,
        menu: isize,
        instance: isize,
        param: *const c_void,
    ) -> isize;
    fn DestroyWindow(window: isize) -> i32;
    fn OpenClipboard(owner: isize) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, data: isize) -> isize;
    fn GetClipboardData(format: u32) -> isize;
    fn RegisterClipboardFormatW(name: *const u16) -> u32;
    fn GetClipboardSequenceNumber() -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> isize;
    fn GlobalLock(memory: isize) -> *mut u8;
    fn GlobalUnlock(memory: isize) -> i32;
    fn GlobalSize(memory: isize) -> usize;
    fn GlobalFree(memory: isize) -> isize;
}

const CF_HDROP: u32 = 15;
const GMEM_MOVEABLE: u32 = 2;
const HWND_MESSAGE: isize = -3;
const EFFECT_MOVE: u32 = 2;
const EFFECT_COPY_OR_LINK: u32 = 5;
/// Size of `DROPFILES`: offset to file list, drop point, then two flags.
const HEADER: usize = 20;

/// `CF_HDROP` block: header, null-terminated UTF-16 paths, and a trailing null terminator.
fn encode(paths: &[PathBuf]) -> Vec<u8> {
    let mut out = Vec::new();
    for field in [HEADER as u32, 0, 0, 0, 1] {
        out.extend_from_slice(&field.to_le_bytes());
    }
    let names = paths.iter().flat_map(|p| p.as_os_str().encode_wide().chain([0])).chain([0]);
    out.extend(names.flat_map(u16::to_le_bytes));
    out
}

/// `None` if the block is truncated or is not a UTF-16 list.
fn decode(bytes: &[u8]) -> Option<Vec<PathBuf>> {
    let field = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if field(16)? == 0 {
        return None;
    }
    let mut units = bytes.get(field(0)? as usize..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]));
    let mut paths = Vec::new();
    loop {
        let mut name = Vec::new();
        loop {
            match units.next()? {
                0 => break,
                unit => name.push(unit),
            }
        }
        if name.is_empty() {
            return Some(paths);
        }
        paths.push(PathBuf::from(OsString::from_wide(&name)));
    }
}

fn failed() -> SfeError {
    SfeError::new(ErrorCode::Io, "Không dùng được clipboard. Đóng app đang giữ nó rồi thử lại.")
}

/// Open clipboard handle. Needs an owner window, otherwise `SetClipboardData` may be rejected.
struct Open(isize);

impl Open {
    fn new() -> Result<Self, SfeError> {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let window = unsafe {
            CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, 0, 0, std::ptr::null())
        };
        // Another app may briefly hold the clipboard open.
        for _ in 0..20 {
            if unsafe { OpenClipboard(window) } != 0 {
                return Ok(Self(window));
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        unsafe { DestroyWindow(window) };
        Err(failed())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
            DestroyWindow(self.0);
        }
    }
}

fn drop_effect() -> u32 {
    let name: Vec<u16> = "Preferred DropEffect\0".encode_utf16().collect();
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
}

fn put(format: u32, bytes: &[u8]) -> Result<(), SfeError> {
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        if memory == 0 {
            return Err(failed());
        }
        let target = GlobalLock(memory);
        if target.is_null() {
            GlobalFree(memory);
            return Err(failed());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target, bytes.len());
        GlobalUnlock(memory);
        // Once accepted, the clipboard owns the memory block; do not free it.
        if SetClipboardData(format, memory) == 0 {
            GlobalFree(memory);
            return Err(failed());
        }
    }
    Ok(())
}

fn get(format: u32) -> Option<Vec<u8>> {
    unsafe {
        let memory = GetClipboardData(format);
        if memory == 0 {
            return None;
        }
        let source = GlobalLock(memory);
        if source.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(source, GlobalSize(memory)).to_vec();
        GlobalUnlock(memory);
        Some(bytes)
    }
}

pub fn write(paths: &[PathBuf], cut: bool) -> Result<(), SfeError> {
    let _open = Open::new()?;
    if unsafe { EmptyClipboard() } == 0 {
        return Err(failed());
    }
    put(CF_HDROP, &encode(paths))?;
    put(drop_effect(), &(if cut { EFFECT_MOVE } else { EFFECT_COPY_OR_LINK }).to_le_bytes())
}

/// Files currently on the clipboard and whether they are cut. `None` if no files are present.
pub fn read() -> Option<(Vec<PathBuf>, bool)> {
    let _open = Open::new().ok()?;
    let paths = decode(&get(CF_HDROP)?)?;
    let cut = get(drop_effect()).is_some_and(|b| b.first().is_some_and(|&e| u32::from(e) & EFFECT_MOVE != 0));
    (!paths.is_empty()).then_some((paths, cut))
}

/// Sequence number that increments whenever clipboard contents change.
pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Clear the clipboard if it still holds the content seen at `seen`; leave it alone if changed.
pub fn clear_if(seen: u32) -> Result<(), SfeError> {
    let _open = Open::new()?;
    // Compare while open: nothing can slip in between the check and the clear.
    if sequence() != seen {
        return Ok(());
    }
    if unsafe { EmptyClipboard() } == 0 { Err(failed()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths() -> Vec<PathBuf> {
        vec![r"C:\Tài liệu\báo cáo.docx".into(), r"D:\a".into()]
    }

    #[test]
    fn encode_decode_round_trip() {
        assert_eq!(decode(&encode(&paths())), Some(paths()));
    }

    #[test]
    fn decode_rejects_truncated_bytes() {
        let bytes = encode(&paths());
        for len in 0..bytes.len() - 1 {
            // Do not panic; reject blocks missing a null terminator.
            assert_eq!(decode(&bytes[..len]), None, "{len}");
        }
    }

    #[test]
    #[ignore = "đè lên clipboard thật"]
    fn clipboard_round_trip() {
        for cut in [true, false] {
            write(&paths(), cut).unwrap();
            assert_eq!(read(), Some((paths(), cut)));
        }
        // Do not clear if something else was copied since reading.
        let seen = sequence();
        write(&paths(), false).unwrap();
        clear_if(seen).unwrap();
        assert!(read().is_some(), "đã xóa mất clipboard mới hơn");
        clear_if(sequence()).unwrap();
        assert_eq!(read(), None);
    }
}
