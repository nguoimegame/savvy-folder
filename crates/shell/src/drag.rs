//! Drag files out of the app via Windows OLE. Runs on the app's UI thread.

use std::path::PathBuf;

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

use crate::wide::encode_shell;

fn failed(what: impl std::fmt::Display) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Không kéo được file: {what}"))
}

/// List of item IDs, freed on drop.
struct Ids(Vec<*const ITEMIDLIST>);

impl Drop for Ids {
    fn drop(&mut self) {
        for &id in &self.0 {
            unsafe { ILFree(Some(id)) };
        }
    }
}

/// Data object matching File Explorer's format so any drop target can read it. Items may come
/// from different folders (e.g. search results).
fn data_object(paths: &[PathBuf]) -> Result<IDataObject, SfeError> {
    let mut ids = Ids(Vec::new());
    for path in paths {
        let name = encode_shell(&plain(path));
        let mut id = std::ptr::null_mut();
        unsafe { SHParseDisplayName(PCWSTR(name.as_ptr()), None, &mut id, 0, None) }.map_err(failed)?;
        ids.0.push(id);
    }
    unsafe { SHCreateShellItemArrayFromIDLists(&ids.0).and_then(|items| items.BindToHandler(None, &BHID_DataObject)) }
        .map_err(failed)
}

/// Returns once the user drops or cancels; `true` if dropped. The target performs the copy or
/// move; the app never deletes source files, so targets expecting a source delete effectively copy.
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

    /// File names that a drop target reads from the data object.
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
