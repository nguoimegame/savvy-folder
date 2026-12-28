//! `sfe-shell-host --browse`: duyệt những nơi chỉ Shell của Windows đọc được (điện thoại, máy ảnh,
//! mạng, FTP), mở và chép mục ở đó, gắn hay ngắt ổ mạng.

use std::io::{BufRead, Write};

use sfe_shell::{BrowseRequest, ShellEntry};
use windows::Win32::NetworkManagement::WNet::{RESOURCETYPE_DISK, WNetConnectionDialog, WNetDisconnectDialog};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::SystemServices::SFGAO_FOLDER;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_RENAMEONCOLLISION, FOLDERID_ComputerFolder,
    FOLDERID_NetworkFolder, FileOperation, IEnumShellItems, IFileOperation, ILFree, IShellItem, SEE_MASK_INVOKEIDLIST,
    SEE_MASK_NOASYNC, SHCreateItemFromParsingName, SHELLEXECUTEINFOW, SHGetIDListFromObject, SHGetKnownFolderItem,
    SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR};

pub fn run() {
    let mut line = String::new();
    if std::io::stdin().lock().read_line(&mut line).is_err() {
        return;
    }
    let Ok(request) = serde_json::from_str::<BrowseRequest>(&line) else { return };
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
            BrowseRequest::Computer => list(&SHGetKnownFolderItem(&FOLDERID_ComputerFolder, Default::default(), None)?),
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

unsafe fn list(folder: &IShellItem) -> windows::core::Result<()> {
    unsafe {
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = std::io::stdout().lock();
        loop {
            let mut next = [None];
            let mut got = 0;
            items.Next(&mut next, Some(&mut got))?;
            let Some(child) = next[0].take().filter(|_| got == 1) else { return Ok(()) };
            let (Ok(shown), Ok(parsing)) = (name(&child, SIGDN_NORMALDISPLAY), name(&child, SIGDN_DESKTOPABSOLUTEPARSING)) else {
                continue;
            };
            let folder = child.GetAttributes(SFGAO_FOLDER).is_ok_and(|a| a.contains(SFGAO_FOLDER));
            serde_json::to_writer(&mut out, &ShellEntry { name: shown, parsing, folder }).ok();
            out.write_all(b"\n").ok();
            out.flush().ok();
        }
    }
}
