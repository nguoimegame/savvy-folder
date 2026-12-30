//! `sfe-shell-host --browse`: browse Windows Shell-only locations (network, FTP), open and copy
//! items there, and map or disconnect network drives.

use sfe_shell::{BrowseRequest, ShellEntry};
use windows::Win32::NetworkManagement::WNet::{RESOURCETYPE_DISK, WNetConnectionDialog, WNetDisconnectDialog};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::SystemServices::SFGAO_FOLDER;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_ComputerFolder, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_RENAMEONCOLLISION, FOLDERID_NetworkFolder,
    FileOperation, IEnumShellItems, IFileOperation, ILFree, IShellItem, SEE_MASK_INVOKEIDLIST, SEE_MASK_NOASYNC,
    SHCreateItemFromParsingName, SHELLEXECUTEINFOW, SHGetIDListFromObject, SHGetKnownFolderItem,
    SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR};

use crate::stdio;

pub fn run() {
    let Ok(request) = stdio::request() else { return };
    if let Err(e) = unsafe { handle(request) } {
        eprintln!("{}", e.message());
        std::process::exit(1);
    }
}

unsafe fn item(parsing: &str) -> windows::core::Result<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(parsing), None) }
}

unsafe fn name(item: &IShellItem, kind: SIGDN) -> windows::core::Result<String> {
    unsafe {
        let raw = item.GetDisplayName(kind)?;
        let out = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(out)
    }
}

unsafe fn handle(request: BrowseRequest) -> windows::core::Result<()> {
    unsafe {
        OleInitialize(None).ok();
        match request {
            BrowseRequest::Devices => devices(),
            BrowseRequest::Network => list(&SHGetKnownFolderItem(&FOLDERID_NetworkFolder, Default::default(), None)?),
            BrowseRequest::Folder(parsing) => list(&item(&parsing)?),
            BrowseRequest::Open(parsing) => {
                let pidl = SHGetIDListFromObject(&item(&parsing)?)?;
                let mut info = SHELLEXECUTEINFOW {
                    cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                    fMask: SEE_MASK_INVOKEIDLIST | SEE_MASK_NOASYNC,
                    lpIDList: pidl.cast(),
                    nShow: SW_SHOWNORMAL.0,
                    ..Default::default()
                };
                let done = ShellExecuteExW(&mut info);
                ILFree(Some(pidl));
                done
            }
            BrowseRequest::Copy { items, dest, silent } => {
                let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
                let quiet = if silent { FOF_SILENT | FOF_NOERRORUI | FOF_NOCONFIRMATION } else { Default::default() };
                operation.SetOperationFlags(FOF_RENAMEONCOLLISION | quiet)?;
                let folder = item(&dest)?;
                for parsing in items {
                    operation.CopyItem(&item(&parsing)?, &folder, PCWSTR::null(), None)?;
                }
                operation.PerformOperations()
            }
            BrowseRequest::MapDrive => {
                let _ = WNetConnectionDialog(Default::default(), RESOURCETYPE_DISK.0);
                Ok(())
            }
            BrowseRequest::UnmapDrive => {
                let _ = WNetDisconnectDialog(None, RESOURCETYPE_DISK.0);
                Ok(())
            }
        }
    }
}

/// External devices in This PC that are not drives: their Shell names point to the WPD driver.
pub(crate) fn is_device(parsing: &str) -> bool {
    let parsing = parsing.to_ascii_lowercase();
    parsing.contains(r"\\?\usb#") || parsing.contains(r"\\?\swd#wpdbusenum")
}

unsafe fn devices() -> windows::core::Result<()> {
    unsafe {
        let computer: IShellItem = SHGetKnownFolderItem(&FOLDERID_ComputerFolder, Default::default(), None)?;
        each(&computer, |entry| {
            if is_device(&entry.parsing) {
                stdio::reply(&entry).ok();
            }
        })
    }
}

unsafe fn list(folder: &IShellItem) -> windows::core::Result<()> {
    unsafe {
        each(folder, |entry| {
            stdio::reply(&entry).ok();
        })
    }
}

unsafe fn each(folder: &IShellItem, mut found: impl FnMut(ShellEntry)) -> windows::core::Result<()> {
    unsafe {
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut next = [None];
            let mut got = 0;
            items.Next(&mut next, Some(&mut got))?;
            let Some(child) = next[0].take().filter(|_| got == 1) else { return Ok(()) };
            let (Ok(shown), Ok(parsing)) = (name(&child, SIGDN_NORMALDISPLAY), name(&child, SIGDN_DESKTOPABSOLUTEPARSING)) else {
                continue;
            };
            let folder = child.GetAttributes(SFGAO_FOLDER).is_ok_and(|a| a.contains(SFGAO_FOLDER));
            found(ShellEntry { name: shown, parsing, folder });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_device;

    #[test]
    fn only_portable_devices_count() {
        assert!(is_device(r"::{20D04FE0-3AEA-1069-A2D8-08002B30309D}\\\?\usb#vid_04e8&pid_6860#r58#{6ac27878}"));
        assert!(!is_device(r"C:\"));
        assert!(!is_device("::{645FF040-5081-101B-9F08-00AA002F954E}"));
    }
}
