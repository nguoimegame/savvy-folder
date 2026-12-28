//! Win32 bỏ dấu chấm và dấu cách ở cuối tên, và coi vài tên là thiết bị. Một đường dẫn thường
//! chứa tên như vậy sẽ trỏ sang file khác; chỉ dạng `\\?\` mới giữ nguyên.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf, Prefix};

const DEVICES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1",
    "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Đường dẫn thường này có bị Win32 hiểu thành chỗ khác không.
pub fn is_ambiguous(path: &Path) -> bool {
    path.components().any(|component| match component {
        Component::Normal(name) => {
            let name = name.to_string_lossy();
            name.ends_with('.') || name.ends_with(' ') || DEVICES.iter().any(|d| name.eq_ignore_ascii_case(d))
        }
        _ => false,
    })
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLongPathNameW(short: *const u16, long: *mut u16, len: u32) -> u32;
}

/// Dạng đầy đủ của một đường dẫn có tên ngắn kiểu `PROGRA~1`. `None` khi không có gì ở đó.
pub fn long(path: &Path) -> Option<PathBuf> {
    let short: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut wide = vec![0u16; 32_768];
    let len = unsafe { GetLongPathNameW(short.as_ptr(), wide.as_mut_ptr(), wide.len() as u32) } as usize;
    (len > 0 && len < wide.len()).then(|| PathBuf::from(OsString::from_wide(&wide[..len])))
}

/// Đường dẫn để đọc ghi: thêm `\\?\` khi cần, còn lại giữ nguyên.
pub fn exact(path: &Path) -> PathBuf {
    let Some(Component::Prefix(prefix)) = path.components().next() else { return path.to_path_buf() };
    if !is_ambiguous(path) {
        return path.to_path_buf();
    }
    let (head, skip) = match prefix.kind() {
        Prefix::Disk(_) => (r"\\?\", 0),
        Prefix::UNC(..) => (r"\\?\UNC", 1),
        _ => return path.to_path_buf(),
    };
    let mut wide: Vec<u16> = head.encode_utf16().collect();
    // Dạng `\\?\` không đổi "/" thành "\" hộ.
    wide.extend(path.as_os_str().encode_wide().skip(skip).map(|c| if c == u16::from(b'/') { u16::from(b'\\') } else { c }));
    PathBuf::from(OsString::from_wide(&wide))
}

/// Bỏ tiền tố `\\?\`, để hiện ra và nhận lại được từ AI.
pub fn plain(path: &Path) -> PathBuf {
    let Some(text) = path.to_str() else { return path.to_path_buf() };
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{share}"));
    }
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text))
}

/// Khóa để so hai đường dẫn: Windows không phân biệt hoa thường, và `\\?\` hay dấu `\` cuối không
/// đổi chỗ được trỏ tới.
pub fn key(path: &Path) -> String {
    plain(path).to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

pub fn same_place(a: &Path, b: &Path) -> bool {
    key(a) == key(b)
}

pub const MIXED_FOLDERS: &str =
    "Các mục đang chọn nằm ở nhiều thư mục. Chọn các mục trong cùng một thư mục để dùng menu.";

/// Các mục có chung một thư mục cha không. So đúng từng chữ: `a` và `A` có thể là hai thư mục khác nhau,
/// và các mục của cùng một lần đọc luôn viết thư mục cha giống nhau.
pub fn same_folder(paths: &[PathBuf]) -> bool {
    let folder = |path: &PathBuf| -> Vec<u16> {
        plain(path).parent().map(|dir| dir.as_os_str().encode_wide().collect()).unwrap_or_default()
    };
    let Some((first, rest)) = paths.split_first() else { return true };
    let first = folder(first);
    rest.iter().all(|path| first == folder(path))
}
