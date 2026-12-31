//! Paths only Windows can read: `shell:` names and shortcut targets.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::path::same_place;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    IPersistFile, STGM_READ,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::Win32::UI::Shell::{
    GPFIDL_DEFAULT, IShellLinkW, SHGetPathFromIDListEx, SHParseDisplayName, ShellLink,
};
use windows::core::{Interface, PCWSTR, PWSTR, w};

use crate::wide::{decode_z, encode_z};

/// Folder a `shell:...` name points to. Virtual locations (Recycle Bin, This PC) have no path.
pub fn shell_folder(name: &str) -> Result<PathBuf, SfeError> {
    apartment(|| unsafe {
        let name = encode_z(Path::new(name));
        let mut pidl = std::ptr::null_mut();
        SHParseDisplayName(PCWSTR(name.as_ptr()), None, &mut pidl, 0, None)
            .map_err(|_| SfeError::new(ErrorCode::NotFound, "Windows không có chỗ nào tên như vậy."))?;
        let mut path = vec![0u16; 32_768];
        let real = SHGetPathFromIDListEx(pidl, &mut path, GPFIDL_DEFAULT).as_bool();
        CoTaskMemFree(Some(pidl.cast()));
        real.then(|| decode_z(&path))
            .filter(|p| p.is_dir())
            .ok_or_else(|| SfeError::new(ErrorCode::Unsupported, "Chỗ này chưa xem được trong app."))
    })
}

/// Target recorded in a shortcut. Does not search for missing targets, so it never shows a dialog.
pub fn link_target(link: &Path) -> Option<PathBuf> {
    apartment(|| read_link(link))
}

/// Shortcuts whose target is accepted by `keep`, each with that target, in order, up to `limit`,
/// without repeating a target.
pub fn link_targets(links: &[PathBuf], limit: usize, keep: impl Fn(&Path) -> bool + Send) -> Vec<(PathBuf, PathBuf)> {
    apartment(move || {
        let mut seen = std::collections::HashSet::new();
        links
            .iter()
            .filter_map(|link| Some((link.clone(), read_link(link)?)))
            .filter(|(_, target)| seen.insert(target.to_string_lossy().to_lowercase()) && keep(target))
            .take(limit)
            .collect()
    })
}

/// Every shortcut that points to `target`.
pub fn links_to(links: &[PathBuf], target: &Path) -> Vec<PathBuf> {
    apartment(|| links.iter().filter(|link| read_link(link).is_some_and(|found| same_place(&found, target))).cloned().collect())
}

fn read_link(link: &Path) -> Option<PathBuf> {
    unsafe {
        let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        shortcut.cast::<IPersistFile>().ok()?.Load(PCWSTR(encode_z(link).as_ptr()), STGM_READ).ok()?;
        let mut path = vec![0u16; 32_768];
        shortcut.GetPath(&mut path, std::ptr::null_mut(), 0).ok()?;
        Some(decode_z(&path)).filter(|p| !p.as_os_str().is_empty())
    }
}

/// Creates shortcut `link` pointing to `target`.
pub fn create_shortcut(target: &Path, link: &Path) -> Result<(), SfeError> {
    let (target, link) = (target.to_path_buf(), link.to_path_buf());
    apartment(move || unsafe {
        let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shortcut.SetPath(PCWSTR(encode_z(&target).as_ptr()))?;
        shortcut.cast::<IPersistFile>()?.Save(PCWSTR(encode_z(&link).as_ptr()), true)
    })
    .map_err(|e: windows::core::Error| SfeError::new(ErrorCode::Io, format!("Không tạo được lối tắt: {}", e.message())))
}

/// Names of Linux distros installed in WSL. Reads the registry only without starting any distro.
pub fn wsl_distros() -> Vec<String> {
    subkey_values(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Lxss"), w!("DistributionName"))
}

/// Names of installed programs, as listed by Windows in Settings. Excludes Store apps.
pub fn installed_programs() -> Vec<String> {
    let all = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall");
    let old = w!("Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall");
    [(HKEY_LOCAL_MACHINE, all), (HKEY_LOCAL_MACHINE, old), (HKEY_CURRENT_USER, all)]
        .into_iter()
        .flat_map(|(root, path)| subkey_values(root, path, w!("DisplayName")))
        .collect()
}

/// String value `value` of each immediate subkey under `path`; subkeys missing it are skipped.
fn subkey_values(root: HKEY, path: PCWSTR, value_name: PCWSTR) -> Vec<String> {
    let mut names = Vec::new();
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(root, path, None, KEY_READ, &mut key).is_err() {
            return names;
        }
        for index in 0.. {
            let mut sub = [0u16; 256];
            let mut len = sub.len() as u32;
            if RegEnumKeyExW(key, index, Some(PWSTR(sub.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            let mut value = [0u16; 256];
            let mut size = size_of_val(&value) as u32;
            let read = RegGetValueW(
                key,
                PCWSTR(sub.as_ptr()),
                value_name,
                RRF_RT_REG_SZ,
                None,
                Some(value.as_mut_ptr().cast()),
                Some(&mut size),
            );
            if read.is_ok() {
                names.push(decode_z(&value).to_string_lossy().into_owned());
            }
        }
        let _ = RegCloseKey(key);
    }
    names
}

/// Default string value of key `HKCU\key`; `None` if missing or not a string.
pub fn user_default_value(key: &str) -> Option<OsString> {
    let key = encode_z(Path::new(key));
    let mut value = vec![0u16; 32_768];
    let mut size = size_of_val(value.as_slice()) as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR::null(),
            RRF_RT_REG_SZ,
            None,
            Some(value.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    read.is_ok().then(|| decode_z(&value).into_os_string())
}

/// Runs `work` on a dedicated thread with COM initialized so it does not clash with the caller's
/// COM mode.
pub(crate) fn apartment<T: Send>(work: impl FnOnce() -> T + Send) -> T {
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
            shortcut.SetPath(PCWSTR(encode_z(target).as_ptr())).unwrap();
            shortcut.cast::<IPersistFile>().unwrap().Save(PCWSTR(encode_z(link).as_ptr()), true).unwrap();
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
    fn many_shortcuts_give_distinct_kept_targets() {
        let dir = tempfile::tempdir().unwrap();
        let [a, b] = ["a.txt", "b.txt"].map(|name| {
            let path = dir.path().join(name);
            std::fs::write(&path, "").unwrap();
            path
        });
        let links: Vec<PathBuf> = [&a, &a, &b]
            .iter()
            .enumerate()
            .map(|(i, target)| {
                let link = dir.path().join(format!("{i}.lnk"));
                make(&link, target);
                link
            })
            .collect();
        assert_eq!(link_targets(&links, 10, |_| true).len(), 2);
        assert_eq!(link_targets(&links, 1, |_| true).len(), 1);
        let kept = link_targets(&links, 10, |p| p.ends_with("b.txt"));
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].0, links[2]);
        let target = link_target(&links[0]).unwrap();
        assert_eq!(links_to(&links, &target), links[..2]);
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
