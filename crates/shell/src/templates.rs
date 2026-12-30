//! File types in the "New" menu, based on `ShellNew` keys registered by Windows and apps.

use std::path::PathBuf;

use windows::Win32::System::Registry::{HKEY_CLASSES_ROOT, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::PCWSTR;

/// Common types; shows whichever ones have `ShellNew` registered on this PC.
const KNOWN: [(&str, &str); 6] = [
    ("docx", "Tài liệu Word"),
    ("xlsx", "Bảng tính Excel"),
    ("pptx", "Bản trình chiếu PowerPoint"),
    ("bmp", "Ảnh Bitmap"),
    ("zip", "Thư mục nén ZIP"),
    ("rtf", "Tài liệu RTF"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub ext: &'static str,
    pub label: &'static str,
    /// Template file to copy; `None` creates an empty file.
    pub source: Option<PathBuf>,
}

/// String value in `HKCR\key`; empty `name` reads the default value.
fn read(key: &str, name: &str) -> Option<String> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, name) = (wide(key), wide(name));
    let mut data = [0u16; 1024];
    let mut size = size_of_val(&data) as u32;
    let found = unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if found.is_err() {
        return None;
    }
    let len = data.iter().position(|&c| c == 0).unwrap_or(data.len());
    Some(String::from_utf16_lossy(&data[..len]))
}

/// Template file may be a full path or just a filename inside the `ShellNew` folder.
fn find(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(name);
    if path.is_absolute() {
        return path.is_file().then_some(path);
    }
    ["SystemRoot", "ProgramData"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|root| PathBuf::from(root).join(if name.is_empty() { "" } else { "ShellNew" }).join(name))
        .chain(std::env::var_os("ProgramData").map(|root| PathBuf::from(root).join(r"Microsoft\Windows\Templates").join(name)))
        .find(|path| path.is_file())
}

pub fn new_templates() -> Vec<Template> {
    KNOWN
        .iter()
        .filter_map(|&(ext, label)| {
            let dotted = format!(".{ext}");
            let keys = [
                read(&dotted, "").map(|kind| format!(r"{dotted}\{kind}\ShellNew")),
                Some(format!(r"{dotted}\ShellNew")),
            ];
            keys.into_iter().flatten().find_map(|key| {
                if let Some(name) = read(&key, "FileName") {
                    return Some(Template { ext, label, source: Some(find(&name)?) });
                }
                read(&key, "NullFile").map(|_| Template { ext, label, source: None })
            })
        })
        .collect()
}
