//! Hỏi Restart Manager của Windows xem chương trình nào đang giữ file.

use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS};
use windows::Win32::System::RestartManager::{
    CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources, RmStartSession,
};
use windows::core::{PCWSTR, PWSTR};

/// Tên các chương trình đang mở một trong những file này. Thư mục không hỏi được nên bỏ qua.
pub fn holders(paths: &[PathBuf]) -> Vec<String> {
    let wide: Vec<Vec<u16>> =
        paths.iter().filter(|p| p.is_file()).take(64).map(|p| p.as_os_str().encode_wide().chain(Some(0)).collect()).collect();
    if wide.is_empty() {
        return Vec::new();
    }
    let files: Vec<PCWSTR> = wide.iter().map(|w| PCWSTR(w.as_ptr())).collect();
    let mut session = 0;
    let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    let mut names = Vec::new();
    unsafe {
        if RmStartSession(&mut session, None, PWSTR(key.as_mut_ptr())) != ERROR_SUCCESS {
            return names;
        }
        if RmRegisterResources(session, Some(&files), None, None) == ERROR_SUCCESS {
            let mut needed = 0;
            let mut count = 0;
            let mut reasons = 0;
            if RmGetList(session, &mut needed, &mut count, None, &mut reasons) == ERROR_MORE_DATA {
                let mut list = vec![RM_PROCESS_INFO::default(); needed as usize + 4];
                count = list.len() as u32;
                if RmGetList(session, &mut needed, &mut count, Some(list.as_mut_ptr()), &mut reasons) == ERROR_SUCCESS {
                    for app in list.iter().take(count as usize) {
                        let end = app.strAppName.iter().position(|&c| c == 0).unwrap_or(app.strAppName.len());
                        let name = String::from_utf16_lossy(&app.strAppName[..end]);
                        if !name.is_empty() && !names.contains(&name) {
                            names.push(name);
                        }
                    }
                }
            }
        }
        let _ = RmEndSession(session);
    }
    names
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_someone_has_open_names_the_holder() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("giu.txt");
        std::fs::write(&file, "x").unwrap();
        assert!(super::holders(std::slice::from_ref(&file)).is_empty());
        let _open = std::fs::File::open(&file).unwrap();
        assert!(!super::holders(&[file.clone()]).is_empty());
        assert!(super::holders(&[dir.path().to_path_buf()]).is_empty());
    }
}
