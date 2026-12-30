//! Win32 strips trailing dots and spaces from names and treats certain names as devices. A normal
//! path containing such a name points to a different file; only the `\\?\` form preserves it.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf, Prefix};

const DEVICES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1",
    "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Whether Win32 would resolve this normal path to a different target.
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

/// Full form of a path containing short names like `PROGRA~1`. `None` if nothing exists there.
pub fn long(path: &Path) -> Option<PathBuf> {
    let short: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut wide = vec![0u16; 32_768];
    let len = unsafe { GetLongPathNameW(short.as_ptr(), wide.as_mut_ptr(), wide.len() as u32) } as usize;
    (len > 0 && len < wide.len()).then(|| PathBuf::from(OsString::from_wide(&wide[..len])))
}

/// Path for I/O: adds `\\?\` when needed, otherwise unchanged.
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
    // The `\\?\` form does not automatically convert "/" to "\".
    wide.extend(path.as_os_str().encode_wide().skip(skip).map(|c| if c == u16::from(b'/') { u16::from(b'\\') } else { c }));
    PathBuf::from(OsString::from_wide(&wide))
}

/// Strips the `\\?\` prefix for display and for round-tripping with AI.
pub fn plain(path: &Path) -> PathBuf {
    let Some(text) = path.to_str() else { return path.to_path_buf() };
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{share}"));
    }
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text))
}

/// Key for comparing two paths: Windows is case-insensitive, and `\\?\` or a trailing `\` does
/// not change the target.
pub fn key(path: &Path) -> String {
    plain(path).to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

pub fn same_place(a: &Path, b: &Path) -> bool {
    key(a) == key(b)
}

pub const MIXED_FOLDERS: &str =
    "Các mục đang chọn nằm ở nhiều thư mục. Chọn các mục trong cùng một thư mục để dùng menu.";

/// Whether the items share the same parent folder. Exact string match: `a` and `A` may be
/// different folders, and items from the same read always format their parent path identically.
pub fn same_folder(paths: &[PathBuf]) -> bool {
    let folder = |path: &PathBuf| -> Vec<u16> {
        plain(path).parent().map(|dir| dir.as_os_str().encode_wide().collect()).unwrap_or_default()
    };
    let Some((first, rest)) = paths.split_first() else { return true };
    let first = folder(first);
    rest.iter().all(|path| first == folder(path))
}
