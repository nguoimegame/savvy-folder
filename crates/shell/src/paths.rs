//! Những đường dẫn chỉ Windows mới đọc được: tên `shell:` và đích của lối tắt.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use sfe_core::error::{ErrorCode, SfeError};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{
    GPFIDL_DEFAULT, IShellLinkW, SHGetPathFromIDListEx, SHParseDisplayName, ShellLink,
};
use windows::core::{Interface, PCWSTR};

/// Thư mục mà một tên `shell:...` chỉ tới. Chỗ ảo (Thùng rác, This PC) không có đường dẫn.
pub fn shell_folder(name: &str) -> Result<PathBuf, SfeError> {
    apartment(|| unsafe {
        let name = wide(Path::new(name));
        let mut pidl = std::ptr::null_mut();
        SHParseDisplayName(PCWSTR(name.as_ptr()), None, &mut pidl, 0, None)
            .map_err(|_| SfeError::new(ErrorCode::NotFound, "Windows không có chỗ nào tên như vậy."))?;
        let mut path = vec![0u16; 32_768];
        let real = SHGetPathFromIDListEx(pidl, &mut path, GPFIDL_DEFAULT).as_bool();
        CoTaskMemFree(Some(pidl.cast()));
        real.then(|| from_wide(&path))
            .filter(|p| p.is_dir())
            .ok_or_else(|| SfeError::new(ErrorCode::Unsupported, "Chỗ này chưa xem được trong app."))
    })
}

/// Đích ghi trong một lối tắt. Không tìm lại đích đã mất, nên không bao giờ hiện hộp thoại.
pub fn link_target(link: &Path) -> Option<PathBuf> {
    apartment(|| unsafe {
        let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        shortcut.cast::<IPersistFile>().ok()?.Load(PCWSTR(wide(link).as_ptr()), STGM_READ).ok()?;
        let mut path = vec![0u16; 32_768];
        shortcut.GetPath(&mut path, std::ptr::null_mut(), 0).ok()?;
        Some(from_wide(&path)).filter(|p| !p.as_os_str().is_empty())
    })
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn from_wide(text: &[u16]) -> PathBuf {
    let len = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    PathBuf::from(OsString::from_wide(&text[..len]))
}

/// Chạy `work` trên một luồng riêng đã mở COM, để không đụng kiểu COM của luồng gọi.
fn apartment<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        let thread = scope.spawn(|| {
            let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
            let done = work();
            if started {
                unsafe { CoUninitialize() };
            }
            done
        });
        thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(link: &Path, target: &Path) {
        apartment(|| unsafe {
            let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            shortcut.SetPath(PCWSTR(wide(target).as_ptr())).unwrap();
            shortcut.cast::<IPersistFile>().unwrap().Save(PCWSTR(wide(link).as_ptr()), true).unwrap();
        })
    }

    #[test]
    fn a_shortcut_gives_back_its_target() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("đích");
        std::fs::create_dir(&target).unwrap();
        let link = dir.path().join("lối tắt.lnk");
        make(&link, &target);
        let found = link_target(&link).unwrap();
        assert!(found.is_dir());
        assert_eq!(found.file_name(), target.file_name());
    }

    #[test]
    fn a_broken_shortcut_has_no_target() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("hỏng.lnk");
        std::fs::write(&link, b"not a shortcut").unwrap();
        assert_eq!(link_target(&link), None);
        assert_eq!(link_target(&dir.path().join("vắng.lnk")), None);
    }

    #[test]
    fn shell_names_lead_to_real_folders_only() {
        assert!(shell_folder("shell:startup").unwrap().is_dir());
        assert_eq!(shell_folder("shell:RecycleBinFolder").unwrap_err().code, ErrorCode::Unsupported);
        assert_eq!(shell_folder("shell:khongcothat").unwrap_err().code, ErrorCode::NotFound);
    }
}
