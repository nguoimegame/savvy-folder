//! Search via Windows Search: file contents, entire PC, and properties (`author:`, `tag:`,
//! `datetaken:`). Uses File Explorer query syntax and prints each result on its own line as it
//! arrives.

use sfe_shell::FindRequest;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Search::{IQueryParser, IQueryParserManager, QueryParserManager, SQRO_DEFAULT};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, IEnumShellItems, ILFree, ISearchFolderItemFactory, IShellItem, SHCreateShellItemArrayFromIDLists,
    SHGetKnownFolderIDList, SHParseDisplayName, SIGDN_FILESYSPATH, SearchFolderItemFactory, FOLDERID_ComputerFolder,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::stdio;

pub fn run() {
    let Ok(request) = stdio::request() else { return };
    if let Err(e) = unsafe { find(&request) } {
        eprintln!("{}", e.message());
        std::process::exit(1);
    }
}

unsafe fn find(request: &FindRequest) -> windows::core::Result<()> {
    unsafe {
        OleInitialize(None)?;
        let manager: IQueryParserManager = CoCreateInstance(&QueryParserManager, None, CLSCTX_INPROC_SERVER)?;
        let parser: IQueryParser = manager.CreateLoadedParser(w!("SystemIndex"), 0x0400)?;
        manager.InitializeOptions(false, true, &parser)?;
        let solution = parser.Parse(&HSTRING::from(request.query.as_str()), None)?;
        let mut tree = None;
        solution.GetQuery(Some(&mut tree), None)?;
        let tree = tree.ok_or_else(windows::core::Error::empty)?;
        // Reference timestamp is required for clauses like `datetaken:last week`.
        let now = GetLocalTime();
        let condition = solution.Resolve(&tree, SQRO_DEFAULT, Some(&now))?;

        let pidl = match &request.scope {
            Some(path) => {
                let wide: Vec<u16> = path.iter().copied().chain([0]).collect();
                let mut pidl = std::ptr::null_mut();
                SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut pidl, 0, None)?;
                pidl
            }
            None => SHGetKnownFolderIDList(&FOLDERID_ComputerFolder, 0, None)?,
        };
        let scope = SHCreateShellItemArrayFromIDLists(&[pidl.cast_const()]);
        ILFree(Some(pidl));
        let factory: ISearchFolderItemFactory = CoCreateInstance(&SearchFolderItemFactory, None, CLSCTX_INPROC_SERVER)?;
        factory.SetScope(&scope?)?;
        factory.SetCondition(&condition)?;
        let folder: IShellItem = factory.GetShellItem()?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;

        for _ in 0..request.limit {
            let mut next = [None];
            let mut got = 0;
            items.Next(&mut next, Some(&mut got))?;
            let Some(item) = next[0].take().filter(|_| got == 1) else { break };
            // Skip virtual items (emails, devices) that have no file system path.
            let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) else { continue };
            let path: Vec<u16> = name.as_wide().to_vec();
            CoTaskMemFree(Some(name.as_ptr().cast()));
            stdio::reply(&path).ok();
        }
        Ok(())
    }
}
