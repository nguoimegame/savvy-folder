//! Small wrapper over registry keys that closes them when done.

use std::path::Path;

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, KEY_READ, KEY_SET_VALUE, REG_BINARY, REG_OPTION_NON_VOLATILE, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegEnumKeyExW, RegEnumValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows::core::{PCWSTR, PWSTR};

use crate::wide::{decode_z, encode_z};

/// Longest key or value name Windows allows, plus the null terminator.
const NAME: usize = 16_384;

fn zero_ended(text: &str) -> Vec<u16> {
    encode_z(Path::new(text))
}

pub(crate) struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

impl Key {
    pub(crate) fn open(root: HKEY, path: &str) -> Option<Key> {
        let mut key = HKEY::default();
        unsafe { RegOpenKeyExW(root, PCWSTR(zero_ended(path).as_ptr()), None, KEY_READ, &mut key) }.is_ok().then_some(Key(key))
    }

    pub(crate) fn child(&self, name: &str) -> Option<Key> {
        Key::open(self.0, name)
    }

    /// Opens for writing, creating the key if missing.
    pub(crate) fn create(root: HKEY, path: &str) -> windows::core::Result<Key> {
        let mut key = HKEY::default();
        unsafe { RegCreateKeyExW(root, PCWSTR(zero_ended(path).as_ptr()), None, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None) }.ok()?;
        Ok(Key(key))
    }

    pub(crate) fn children(&self) -> Vec<String> {
        self.names(|index, name, len| unsafe { RegEnumKeyExW(self.0, index, Some(name), len, None, None, None, None) }.is_ok())
    }

    pub(crate) fn values(&self) -> Vec<String> {
        self.names(|index, name, len| unsafe { RegEnumValueW(self.0, index, Some(name), len, None, None, None, None) }.is_ok())
    }

    fn names(&self, next: impl Fn(u32, PWSTR, *mut u32) -> bool) -> Vec<String> {
        let mut buffer = vec![0u16; NAME];
        let mut names = Vec::new();
        for index in 0.. {
            let mut len = buffer.len() as u32;
            if !next(index, PWSTR(buffer.as_mut_ptr()), &mut len) {
                break;
            }
            // A name that is not valid text could not be looked up again.
            names.extend(String::from_utf16(&buffer[..len as usize]).ok());
        }
        names
    }

    /// Text value, with `%NAME%` expanded where the registry marks it so. `None` if empty.
    pub(crate) fn text(&self, name: &str) -> Option<String> {
        let name = zero_ended(name);
        let mut value = vec![0u16; 32_768];
        let mut size = size_of_val(value.as_slice()) as u32;
        let read = unsafe { RegGetValueW(self.0, PCWSTR::null(), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, Some(value.as_mut_ptr().cast()), Some(&mut size)) };
        (read == ERROR_SUCCESS).then(|| decode_z(&value).to_string_lossy().trim().to_string()).filter(|text| !text.is_empty())
    }

    pub(crate) fn number(&self, name: &str) -> Option<u32> {
        let name = zero_ended(name);
        let mut value = 0u32;
        let mut size = size_of::<u32>() as u32;
        let read = unsafe { RegGetValueW(self.0, PCWSTR::null(), PCWSTR(name.as_ptr()), RRF_RT_REG_DWORD, None, Some((&raw mut value).cast()), Some(&mut size)) };
        (read == ERROR_SUCCESS).then_some(value)
    }

    pub(crate) fn bytes(&self, name: &str) -> Option<Vec<u8>> {
        let name = zero_ended(name);
        let mut value = vec![0u8; 256];
        let mut size = value.len() as u32;
        let read = unsafe { RegGetValueW(self.0, PCWSTR::null(), PCWSTR(name.as_ptr()), RRF_RT_REG_BINARY, None, Some(value.as_mut_ptr().cast()), Some(&mut size)) };
        (read == ERROR_SUCCESS).then(|| {
            value.truncate(size as usize);
            value
        })
    }

    pub(crate) fn set_bytes(&self, name: &str, value: &[u8]) -> windows::core::Result<()> {
        unsafe { RegSetValueExW(self.0, PCWSTR(zero_ended(name).as_ptr()), None, REG_BINARY, Some(value)) }.ok()
    }
}
