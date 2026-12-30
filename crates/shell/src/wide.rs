//! Paths travel between processes and into Win32 as UTF-16 code units so unusual names are not
//! corrupted.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

pub fn encode(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().collect()
}

/// Null-terminated for Win32 functions taking a pointer.
pub fn encode_z(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// For Shell APIs: they only accept backslashes.
pub fn encode_shell(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().map(|c| if c == u16::from(b'/') { u16::from(b'\\') } else { c }).chain([0]).collect()
}

pub fn decode(text: &[u16]) -> PathBuf {
    PathBuf::from(OsString::from_wide(text))
}

/// Win32 string written into a pre-allocated buffer: take only up to the first null terminator.
pub fn decode_z(text: &[u16]) -> PathBuf {
    let len = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    decode(&text[..len])
}
