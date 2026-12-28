//! Mã file của NTFS: giữ nguyên khi file được đổi tên hay chuyển chỗ trong cùng ổ đĩa.

use std::ffi::{OsString, c_void};
use std::fs::{File, OpenOptions};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::{Path, PathBuf};

use crate::path::{exact, plain};

#[repr(C)]
struct FileIdDescriptor {
    size: u32,
    kind: u32,
    id: [u64; 2],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    /// BY_HANDLE_FILE_INFORMATION là 13 số 32 bit; khai báo giống `space/watch.rs`.
    fn GetFileInformationByHandle(file: *mut c_void, info: *mut [u32; 13]) -> i32;
    fn OpenFileById(volume: isize, id: *const FileIdDescriptor, access: u32, share: u32, security: *const c_void, flags: u32) -> isize;
    fn GetFinalPathNameByHandleW(file: isize, path: *mut u16, len: u32, flags: u32) -> u32;
}

/// Mở được cả thư mục.
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const SHARE_ALL: u32 = 7;
const INVALID: isize = -1;

fn open(path: &Path) -> Option<File> {
    // Chỉ cần đọc thuộc tính, không giữ file của ai.
    OpenOptions::new().access_mode(0).share_mode(SHARE_ALL).custom_flags(BACKUP_SEMANTICS).open(exact(path)).ok()
}

/// Số ổ đĩa và mã file.
fn info(file: &File) -> Option<(u32, u64)> {
    let mut info = [0u32; 13];
    // SAFETY: handle đang mở, `info` đúng cỡ của BY_HANDLE_FILE_INFORMATION.
    let done = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) };
    (done != 0).then(|| (info[7], u64::from(info[11]) << 32 | u64::from(info[12])))
}

/// `ổ:mã`, ghi dạng hệ 16. `None` nếu file không còn hay ổ đĩa không có mã file.
pub fn id_of(path: &Path) -> Option<String> {
    let (volume, index) = info(&open(path)?)?;
    (index != 0).then(|| format!("{volume:x}:{index:x}"))
}

/// Chỗ hiện giờ của file mang mã `id`, tìm trên ổ đĩa chứa `near` (đường dẫn cũ của nó).
pub fn find(id: &str, near: &Path) -> Option<PathBuf> {
    let (volume, index) = id.split_once(':')?;
    let volume = u32::from_str_radix(volume, 16).ok()?;
    let index = u64::from_str_radix(index, 16).ok()?;
    let root = near.ancestors().last()?;
    let hint = open(root)?;
    // Ổ đĩa ở chữ cái này đã là ổ khác.
    if info(&hint)?.0 != volume {
        return None;
    }
    let wanted = FileIdDescriptor { size: size_of::<FileIdDescriptor>() as u32, kind: 0, id: [index, 0] };
    // SAFETY: `wanted` là FILE_ID_DESCRIPTOR kiểu FileIdType; handle trả về được `File` đóng lại.
    let found = unsafe {
        let handle = OpenFileById(hint.as_raw_handle() as isize, &wanted, 0, SHARE_ALL, std::ptr::null(), BACKUP_SEMANTICS);
        if handle == INVALID {
            return None;
        }
        File::from_raw_handle(handle as *mut c_void)
    };
    let mut name = vec![0u16; 32768];
    // SAFETY: bộ đệm đủ cho đường dẫn dài nhất của Windows.
    let len = unsafe { GetFinalPathNameByHandleW(found.as_raw_handle() as isize, name.as_mut_ptr(), name.len() as u32, 0) } as usize;
    (len > 0 && len < name.len()).then(|| plain(Path::new(&OsString::from_wide(&name[..len]))))
}
