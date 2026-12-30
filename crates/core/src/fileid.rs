//! NTFS file IDs: stay unchanged when a file is renamed or moved within the same drive.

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
    /// BY_HANDLE_FILE_INFORMATION is 13 32-bit integers; declared the same as in `space/watch.rs`.
    fn GetFileInformationByHandle(file: *mut c_void, info: *mut [u32; 13]) -> i32;
    fn OpenFileById(volume: isize, id: *const FileIdDescriptor, access: u32, share: u32, security: *const c_void, flags: u32) -> isize;
    fn GetFinalPathNameByHandleW(file: isize, path: *mut u16, len: u32, flags: u32) -> u32;
}

/// Allows opening folders as well.
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const SHARE_ALL: u32 = 7;
const INVALID: isize = -1;

fn open(path: &Path) -> Option<File> {
    // Only read attributes, without locking anyone else's file.
    OpenOptions::new().access_mode(0).share_mode(SHARE_ALL).custom_flags(BACKUP_SEMANTICS).open(exact(path)).ok()
}

/// Volume serial number and file ID.
fn info(file: &File) -> Option<(u32, u64)> {
    let mut info = [0u32; 13];
    // SAFETY: handle is open and `info` matches the size of BY_HANDLE_FILE_INFORMATION.
    let done = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) };
    (done != 0).then(|| (info[7], u64::from(info[11]) << 32 | u64::from(info[12])))
}

/// `drive:id` formatted in hex. `None` if the file is gone or the drive has no file IDs.
pub fn id_of(path: &Path) -> Option<String> {
    let (volume, index) = info(&open(path)?)?;
    (index != 0).then(|| format!("{volume:x}:{index:x}"))
}

/// Current location of the file with `id`, looked up on the drive containing `near` (its old path).
pub fn find(id: &str, near: &Path) -> Option<PathBuf> {
    let (volume, index) = id.split_once(':')?;
    let volume = u32::from_str_radix(volume, 16).ok()?;
    let index = u64::from_str_radix(index, 16).ok()?;
    let root = near.ancestors().last()?;
    let hint = open(root)?;
    // The drive at this letter is now a different volume.
    if info(&hint)?.0 != volume {
        return None;
    }
    let wanted = FileIdDescriptor { size: size_of::<FileIdDescriptor>() as u32, kind: 0, id: [index, 0] };
    // SAFETY: `wanted` is a FileIdType FILE_ID_DESCRIPTOR; the returned handle is closed by `File`.
    let found = unsafe {
        let handle = OpenFileById(hint.as_raw_handle() as isize, &wanted, 0, SHARE_ALL, std::ptr::null(), BACKUP_SEMANTICS);
        if handle == INVALID {
            return None;
        }
        File::from_raw_handle(handle as *mut c_void)
    };
    let mut name = vec![0u16; 32768];
    // SAFETY: buffer is large enough for the longest Windows path.
    let len = unsafe { GetFinalPathNameByHandleW(found.as_raw_handle() as isize, name.as_mut_ptr(), name.len() as u32, 0) } as usize;
    (len > 0 && len < name.len()).then(|| plain(Path::new(&OsString::from_wide(&name[..len]))))
}
