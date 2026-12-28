//! Kéo file từ app sang chỗ khác bằng OLE của Windows. Chạy trên luồng giao diện của app.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::path::plain;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_DataObject, ILFree, SHCreateShellItemArrayFromIDLists, SHDoDragDrop, SHParseDisplayName,
};
use windows::core::PCWSTR;

fn failed(what: impl std::fmt::Display) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Không kéo được file: {what}"))
}

/// Danh sách ID của các mục, giải phóng khi bỏ.
struct Ids(Vec<*const ITEMIDLIST>);

impl Drop for Ids {
    fn drop(&mut self) {
        for &id in &self.0 {
            unsafe { ILFree(Some(id)) };
        }
    }
}

fn shell_path(path: &Path) -> PathBuf {
    PathBuf::from(plain(path).to_string_lossy().replace('/', "\\"))
}

/// Gói dữ liệu như File Explorer tạo, nên mọi app nhận file đều đọc được. Các mục có thể nằm ở
/// nhiều thư mục khác nhau (kết quả tìm kiếm).
fn data_object(paths: &[PathBuf]) -> Result<IDataObject, SfeError> {
    let mut ids = Ids(Vec::new());
    for path in paths {
        let wide: Vec<u16> = shell_path(path).as_os_str().encode_wide().chain([0]).collect();
        let mut id = std::ptr::null_mut();
        unsafe { SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut id, 0, None) }.map_err(failed)?;
        ids.0.push(id);
    }
    unsafe { SHCreateShellItemArrayFromIDLists(&ids.0).and_then(|items| items.BindToHandler(None, &BHID_DataObject)) }
        .map_err(failed)
}

/// Trả về khi người dùng thả hay bỏ; `true` nếu đã thả. Nơi nhận tự chép hay dời; app không bao
/// giờ xóa file nguồn, nên nơi nhận nào chờ nguồn xóa thì chỉ thành sao chép.
pub fn drag(window: isize, paths: &[PathBuf]) -> Result<bool, SfeError> {
    let data = data_object(paths)?;
    let effect = unsafe {
        SHDoDragDrop(Some(HWND(window as *mut _)), &data, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK)
    }
    .map_err(failed)?;
    Ok(effect != DROPEFFECT_NONE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
    use windows::Win32::System::Ole::CF_HDROP;
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

    fn list_format() -> FORMATETC {
        FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        }
    }

    /// Tên các file mà nơi nhận đọc được từ gói.
    fn dropped_names(data: &IDataObject) -> Vec<String> {
        unsafe {
            let medium = data.GetData(&list_format()).unwrap();
            let drop = HDROP(medium.u.hGlobal.0);
            let names = (0..DragQueryFileW(drop, u32::MAX, None))
                .map(|i| {
                    let mut name = vec![0u16; 1024];
                    let len = DragQueryFileW(drop, i, Some(&mut name)) as usize;
                    let full = PathBuf::from(String::from_utf16_lossy(&name[..len]));
                    full.file_name().unwrap().to_string_lossy().into_owned()
                })
                .collect();
            names
        }
    }

    #[test]
    fn items_from_different_folders_make_one_package() {
        let d = tempfile::tempdir().unwrap();
        let sub = d.path().join("thu-muc");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("Tài liệu.txt"), "x").unwrap();
        std::fs::write(d.path().join("a.txt"), "x").unwrap();
        let _ = unsafe { windows::Win32::System::Ole::OleInitialize(None) };
        let paths = [d.path().join("a.txt"), sub.join("Tài liệu.txt")];
        let data = data_object(&paths).unwrap();
        assert_eq!(dropped_names(&data), ["a.txt", "Tài liệu.txt"]);
        assert_eq!(dropped_names(&data_object(&paths[..1]).unwrap()), ["a.txt"]);
        assert!(data_object(&[d.path().join("không có")]).is_err());
    }
}
