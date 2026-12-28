//! Tìm bằng bộ tìm kiếm của Windows: nội dung file, cả máy, và thuộc tính (`author:`, `tag:`,
//! `datetaken:`). Câu tìm theo cú pháp của File Explorer. In mỗi kết quả một dòng ngay khi có.

use std::io::{BufRead, Write};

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

pub fn run() {
    let mut line = String::new();
    if std::io::stdin().lock().read_line(&mut line).is_err() {
        return;
    }
    let Ok(request) = serde_json::from_str::<FindRequest>(&line) else { return };
    let code = match unsafe { find(&request) } {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{}", e.message());
            1
        }
    };
    std::process::exit(code);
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
        // Cần mốc thời gian cho các điều kiện như `datetaken:last week`.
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

        let mut out = std::io::stdout().lock();
        for _ in 0..request.limit {
            let mut next = [None];
            let mut got = 0;
            items.Next(&mut next, Some(&mut got))?;
            let Some(item) = next[0].take().filter(|_| got == 1) else { break };
            // Mục ảo (email, thiết bị) không có đường dẫn thì bỏ.
            let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) else { continue };
            let path: Vec<u16> = name.as_wide().to_vec();
            CoTaskMemFree(Some(name.as_ptr().cast()));
            serde_json::to_writer(&mut out, &path).ok();
            out.write_all(b"\n").ok();
            out.flush().ok();
        }
        Ok(())
    }
}
