//! Single STA thread: receives requests through a hidden window so dialogs opened by the menu
//! (Properties, etc.) keep pumping messages while waiting for the next request.

use std::cell::RefCell;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::path::{MIXED_FOLDERS, same_folder};
use sfe_shell::{Action, MenuItem, MenuOutcome, Reply, Request, WinVerb, expired, wide};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, IDropTarget, OleFlushClipboard, OleInitialize};
use windows::Win32::System::SystemServices::MK_LBUTTON;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    CMF_CANRENAME, CMF_NORMAL, CMIC_MASK_PTINVOKE, GCS_VERBW, CMINVOKECOMMANDINFO, CMINVOKECOMMANDINFOEX, IContextMenu,
    IContextMenu2, IContextMenu3, ILFree, IShellFolder, SEE_MASK_INVOKEIDLIST, SEE_MASK_NOASYNC,
    SEE_MASK_UNICODE, OAIF_ALLOW_REGISTRATION, OAIF_EXEC, OPENASINFO, SHBindToParent, SHGetDesktopFolder, SHOpenWithDialog, SHELLEXECUTEINFOW, SHMultiFileProperties, SHParseDisplayName, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCSTR, PCWSTR, PSTR, PWSTR, w};
use crate::stdio;

const WM_REQUEST: u32 = WM_APP + 1;
const FIRST_ID: u32 = 1;
const LAST_ID: u32 = 0x7FFF;

/// The first menu query in a new process makes Windows load modern shell extensions (WinRAR,
/// VS Code, etc.) in the background, leaving them out of that first menu. Windows does not signal
/// when loading finishes; measured at 0.5-1 seconds, so we wait with extra margin.
const LOAD_TIME: Duration = Duration::from_millis(1500);
static LOAD_STARTED: OnceLock<Instant> = OnceLock::new();

thread_local! {
    /// Currently open menu, so wndproc can forward draw and submenu-population messages to extensions.
    static ACTIVE: RefCell<Option<IContextMenu>> = const { RefCell::new(None) };
    /// Menu loaded for the app to draw itself, waiting for the user to pick an item.
    static LOADED: RefCell<Option<Loaded>> = const { RefCell::new(None) };
}

struct Loaded {
    token: u32,
    context: IContextMenu,
    _menu: Menu,
}

/// `menus`: preload extensions because this process will be queried for menus.
pub fn run(menus: bool) {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = OleInitialize(None);
        let hwnd = create_window().expect("không tạo được cửa sổ");
        let target = hwnd.0 as isize;
        std::thread::spawn(move || read_requests(HWND(target as *mut _)));
        if menus {
            load_extensions(hwnd);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        LOADED.take();
        // Copy/Cut commands keep data in this process; flush to the clipboard before exiting.
        let _ = OleFlushClipboard();
    }
}

fn read_requests(hwnd: HWND) {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let boxed = Box::into_raw(Box::new(line));
        unsafe {
            if PostMessageW(Some(hwnd), WM_REQUEST, WPARAM(0), LPARAM(boxed as isize)).is_err() {
                break;
            }
        }
    }
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

unsafe fn create_window() -> windows::core::Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: w!("SfeShellHost"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("SfeShellHost"),
            w!("SfeShellHost"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_REQUEST => {
                let line = Box::from_raw(lparam.0 as *mut String);
                answer(hwnd, &line);
                LRESULT(0)
            }
            WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR => {
                forward(msg, wparam, lparam).unwrap_or_else(|| DefWindowProcW(hwnd, msg, wparam, lparam))
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn forward(msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let menu = ACTIVE.with(|a| a.borrow().clone())?;
    unsafe {
        if let Ok(menu3) = menu.cast::<IContextMenu3>() {
            let mut result = LRESULT(0);
            menu3.HandleMenuMsg2(msg, wparam, lparam, Some(&mut result)).ok()?;
            Some(result)
        } else {
            menu.cast::<IContextMenu2>().ok()?.HandleMenuMsg(msg, wparam, lparam).ok()?;
            Some(LRESULT(0))
        }
    }
}

fn answer(hwnd: HWND, line: &str) {
    let reply = stdio::parse(line).and_then(|request| handle(hwnd, &request)).unwrap_or_else(Reply::Error);
    let _ = stdio::reply(&reply);
}

fn win_error(e: windows::core::Error) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Menu của Windows gặp lỗi: {}", e.message()))
}

struct Pidl(*mut ITEMIDLIST);

impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { ILFree(Some(self.0)) };
    }
}

fn parse(path: &Path) -> Result<Pidl, SfeError> {
    let name = wide::encode_shell(path);
    let mut pidl = std::ptr::null_mut();
    unsafe { SHParseDisplayName(PCWSTR(name.as_ptr()), None, &mut pidl, 0, None) }
        .map_err(|_| SfeError::new(ErrorCode::NotFound, "Không tìm thấy file hoặc thư mục."))?;
    Ok(Pidl(pidl))
}

/// Paths must share the same parent folder: Windows takes one folder plus child names, so items
/// from another folder would resolve to same-named files in the first folder.
fn ui_object<T: Interface>(hwnd: HWND, paths: &[PathBuf]) -> Result<T, SfeError> {
    if !same_folder(paths) {
        return Err(SfeError::new(ErrorCode::Unsupported, MIXED_FOLDERS));
    }
    let pidls = paths.iter().map(|p| parse(p)).collect::<Result<Vec<_>, _>>()?;
    let mut folder: Option<IShellFolder> = None;
    let mut children = Vec::new();
    for pidl in &pidls {
        let mut child = std::ptr::null_mut();
        let parent: IShellFolder = unsafe { SHBindToParent(pidl.0, Some(&mut child)) }.map_err(win_error)?;
        folder.get_or_insert(parent);
        children.push(child as *const ITEMIDLIST);
    }
    let folder = folder.ok_or_else(|| SfeError::new(ErrorCode::Invalid, "Chưa chọn mục nào."))?;
    unsafe { folder.GetUIObjectOf(hwnd, &children, None) }.map_err(win_error)
}

/// Queries a menu and discards it just to make Windows start loading extensions.
fn load_extensions(hwnd: HWND) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = ui_object::<IContextMenu>(hwnd, &[exe]).and_then(|context| fill(&context));
    }
    let _ = LOAD_STARTED.set(Instant::now());
}

fn wait_for_extensions() {
    if let Some(started) = LOAD_STARTED.get() {
        std::thread::sleep(LOAD_TIME.saturating_sub(started.elapsed()));
    }
}

fn fill(context: &IContextMenu) -> Result<Menu, SfeError> {
    let menu = Menu(unsafe { CreatePopupMenu() }.map_err(win_error)?);
    unsafe { context.QueryContextMenu(menu.0, 0, FIRST_ID, LAST_ID, CMF_NORMAL | CMF_CANRENAME) }.ok().map_err(win_error)?;
    Ok(menu)
}

struct Menu(HMENU);

impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyMenu(self.0);
        }
    }
}

/// Like double-clicking in File Explorer: runs with the default program in the file's folder.
fn open(hwnd: HWND, path: &Path) -> Result<Reply, SfeError> {
    // Check upfront so missing items return an error instead of showing a Windows dialog.
    parse(path)?;
    let file = wide::encode_z(path);
    let folder = path.parent().map(wide::encode_z);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC,
        hwnd,
        lpFile: PCWSTR(file.as_ptr()),
        lpDirectory: folder.as_ref().map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info) }.map_err(win_error)?;
    Ok(Reply::Outcome(MenuOutcome::Invoked))
}

/// Same as the Properties command in the Windows context menu.
fn properties(hwnd: HWND, paths: &[PathBuf]) -> Result<Reply, SfeError> {
    let _ = unsafe { SetForegroundWindow(hwnd) };
    if let [path] = paths {
        let pidl = parse(path)?;
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC | SEE_MASK_INVOKEIDLIST,
            hwnd,
            lpVerb: w!("properties"),
            lpIDList: pidl.0.cast(),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        unsafe { ShellExecuteExW(&mut info) }.map_err(win_error)?;
    } else {
        let data: IDataObject = ui_object(hwnd, paths)?;
        unsafe { SHMultiFileProperties(&data, 0) }.map_err(win_error)?;
    }
    Ok(Reply::Outcome(MenuOutcome::Invoked))
}

fn first(paths: &[PathBuf]) -> Result<&PathBuf, SfeError> {
    paths.first().ok_or_else(|| SfeError::new(ErrorCode::Invalid, "Chưa chọn mục nào."))
}

/// Invokes a command by name, as if clicking it in the Windows context menu.
fn run_verb(hwnd: HWND, verb: WinVerb, paths: &[PathBuf]) -> Result<Reply, SfeError> {
    let name: PCSTR = match verb {
        WinVerb::Share => PCSTR(c"Windows.ModernShare".as_ptr().cast()),
        WinVerb::Eject => PCSTR(c"eject".as_ptr().cast()),
        WinVerb::Format => PCSTR(c"format".as_ptr().cast()),
    };
    let context: IContextMenu = ui_object(hwnd, paths)?;
    let _menu = fill(&context)?;
    let _ = unsafe { SetForegroundWindow(hwnd) };
    let info = CMINVOKECOMMANDINFO {
        cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
        hwnd,
        lpVerb: name,
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { context.InvokeCommand(&info) }.map_err(win_error)?;
    Ok(Reply::Outcome(MenuOutcome::Invoked))
}

fn open_with(hwnd: HWND, paths: &[PathBuf]) -> Result<Reply, SfeError> {
    let file = wide::encode_z(first(paths)?);
    let info = OPENASINFO { pcszFile: PCWSTR(file.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_EXEC | OAIF_ALLOW_REGISTRATION };
    let _ = unsafe { SetForegroundWindow(hwnd) };
    // Closing the dialog also returns an error, so ignore it.
    let _ = unsafe { SHOpenWithDialog(Some(hwnd), &info) };
    Ok(Reply::Outcome(MenuOutcome::Invoked))
}

/// Like picking a target under "Send to": drops the files onto that destination.
fn send_to(hwnd: HWND, paths: &[PathBuf]) -> Result<Reply, SfeError> {
    let target = std::slice::from_ref(first(paths)?);
    let drop_target: IDropTarget = ui_object(hwnd, target)?;
    let data: IDataObject = ui_object(hwnd, &paths[1..])?;
    let _ = unsafe { SetForegroundWindow(hwnd) };
    let mut effect = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
    let at = Default::default();
    unsafe {
        drop_target.DragEnter(&data, MK_LBUTTON, at, &mut effect).map_err(win_error)?;
        drop_target.Drop(&data, MK_LBUTTON, at, &mut effect).map_err(win_error)?;
    }
    Ok(Reply::Outcome(MenuOutcome::Invoked))
}

fn background(hwnd: HWND, paths: &[PathBuf], at: Option<(i32, i32)>) -> Result<Reply, SfeError> {
    let pidl = parse(first(paths)?)?;
    let desktop = unsafe { SHGetDesktopFolder() }.map_err(win_error)?;
    let folder: IShellFolder = unsafe { desktop.BindToObject(pidl.0, None) }.map_err(win_error)?;
    let context: IContextMenu = unsafe { folder.CreateViewObject(hwnd) }.map_err(win_error)?;
    LOADED.take();
    wait_for_extensions();
    let menu = fill(&context)?;
    ACTIVE.with(|a| *a.borrow_mut() = Some(context.clone()));
    let reply = show(hwnd, &context, &menu, at);
    ACTIVE.with(|a| *a.borrow_mut() = None);
    reply
}

fn handle(hwnd: HWND, request: &Request) -> Result<Reply, SfeError> {
    match request.action {
        Action::Open => {
            let paths = request.paths();
            let first = paths.first().ok_or_else(|| SfeError::new(ErrorCode::Invalid, "Chưa chọn mục nào."))?;
            return open(hwnd, first);
        }
        Action::Properties => return properties(hwnd, &request.paths()),
        Action::Verb(verb) => return run_verb(hwnd, verb, &request.paths()),
        Action::OpenWith => return open_with(hwnd, &request.paths()),
        Action::SendTo => return send_to(hwnd, &request.paths()),
        Action::Background => return background(hwnd, &request.paths(), request.at),
        Action::Invoke { token, id } => {
            // Take it out: the command may open a dialog, and each menu only runs one command.
            let loaded = take_loaded(token).ok_or_else(expired)?;
            let mut at = POINT::default();
            let _ = unsafe { GetCursorPos(&mut at) };
            let _ = unsafe { SetForegroundWindow(hwnd) };
            return invoke(hwnd, &loaded.context, id, at);
        }
        Action::Release { token } => {
            take_loaded(token);
            return Ok(Reply::Outcome(MenuOutcome::Cancelled));
        }
        Action::List | Action::Show | Action::Load { .. } => {}
    }
    LOADED.take();
    wait_for_extensions();
    let context: IContextMenu = ui_object(hwnd, &request.paths())?;
    let menu = fill(&context)?;
    ACTIVE.with(|a| *a.borrow_mut() = Some(context.clone()));
    let reply = match request.action {
        Action::Show => show(hwnd, &context, &menu, request.at),
        Action::Load { .. } => Ok(Reply::Items(tidy(read_items(menu.0, 0, Some(&context))))),
        _ => Ok(Reply::Items(read_items(menu.0, 0, None))),
    };
    ACTIVE.with(|a| *a.borrow_mut() = None);
    if let Action::Load { token } = request.action {
        LOADED.set(Some(Loaded { token, context, _menu: menu }));
    }
    reply
}

fn take_loaded(token: u32) -> Option<Loaded> {
    LOADED.with(|l| l.borrow_mut().take_if(|l| l.token == token))
}

fn show(hwnd: HWND, context: &IContextMenu, menu: &Menu, at: Option<(i32, i32)>) -> Result<Reply, SfeError> {
    let point = match at {
        Some((x, y)) => POINT { x, y },
        None => {
            let mut p = POINT::default();
            unsafe { GetCursorPos(&mut p) }.map_err(win_error)?;
            p
        }
    };
    let chosen = unsafe {
        let _ = SetForegroundWindow(hwnd);
        TrackPopupMenuEx(menu.0, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, point.x, point.y, hwnd, None).0 as u32
    };
    if chosen == 0 {
        return Ok(Reply::Outcome(MenuOutcome::Cancelled));
    }
    invoke(hwnd, context, chosen, point)
}

fn invoke(hwnd: HWND, context: &IContextMenu, id: u32, point: POINT) -> Result<Reply, SfeError> {
    let verb = id.checked_sub(FIRST_ID).ok_or_else(expired)? as usize;
    if let Some(outcome) = verb_of(context, verb).as_deref().and_then(delegated) {
        return Ok(Reply::Outcome(outcome));
    }
    let info = CMINVOKECOMMANDINFOEX {
        cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
        fMask: SEE_MASK_UNICODE | CMIC_MASK_PTINVOKE,
        hwnd,
        lpVerb: PCSTR(verb as *const u8),
        lpVerbW: PCWSTR(verb as *const u16),
        nShow: SW_SHOWNORMAL.0,
        ptInvoke: point,
        ..Default::default()
    };
    unsafe { context.InvokeCommand((&raw const info).cast::<CMINVOKECOMMANDINFO>()) }.map_err(win_error)?;
    Ok(Reply::Outcome(MenuOutcome::Invoked))
}

/// Canonical language-independent verb name. Many extensions leave it unset.
fn verb_of(context: &IContextMenu, id: usize) -> Option<String> {
    let mut name = [0u16; 64];
    // With `GCS_VERBW`, the output buffer is a UTF-16 string even though the type is declared as bytes.
    unsafe { context.GetCommandString(id, GCS_VERBW, None, PSTR(name.as_mut_ptr().cast()), name.len() as u32) }.ok()?;
    let end = name.iter().position(|&c| c == 0)?;
    Some(String::from_utf16_lossy(&name[..end]))
}

fn delegated(verb: &str) -> Option<MenuOutcome> {
    [("delete", MenuOutcome::Delete), ("paste", MenuOutcome::Paste), ("rename", MenuOutcome::Rename)]
        .into_iter()
        .find_map(|(name, outcome)| verb.eq_ignore_ascii_case(name).then_some(outcome))
}

/// Commands the app's own menu already provides.
fn in_app(verb: &str) -> bool {
    ["open", "cut", "copy", "paste", "delete", "rename", "properties"].iter().any(|own| verb.eq_ignore_ascii_case(own))
}

/// Strips & access-key markers (`&&` becomes a literal &) and any "\tCtrl+C" suffix.
fn plain_title(raw: &str) -> String {
    let mut title = String::new();
    let mut chars = raw.split('\t').next().unwrap_or_default().chars();
    while let Some(c) = chars.next() {
        if c != '&' {
            title.push(c);
        } else if let Some(next) = chars.next() {
            title.push(next);
        }
    }
    title
}

/// Reads menu items, including submenus that extensions only populate when opened. With `for_app`,
/// skips commands the app already provides and also reads icons.
fn read_items(menu: HMENU, depth: u32, for_app: Option<&IContextMenu>) -> Vec<MenuItem> {
    let count = unsafe { GetMenuItemCount(Some(menu)) }.max(0) as u32;
    let mut items = Vec::new();
    for position in 0..count {
        let mut text = [0u16; 260];
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_STRING | MIIM_SUBMENU | MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_BITMAP,
            dwTypeData: PWSTR(text.as_mut_ptr()),
            cch: text.len() as u32,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(menu, position, true, &mut info) }.is_err() {
            continue;
        }
        if info.fType.contains(MFT_SEPARATOR) {
            items.push(MenuItem { separator: true, ..Default::default() });
            continue;
        }
        let title = plain_title(&String::from_utf16_lossy(&text[..(info.cch as usize).min(text.len())]));
        let submenu = !info.hSubMenu.is_invalid();
        let id = if !submenu && (FIRST_ID..=LAST_ID).contains(&info.wID) { info.wID } else { 0 };
        if let Some(context) = for_app {
            let own = id != 0 && verb_of(context, (id - FIRST_ID) as usize).is_some_and(|verb| in_app(&verb));
            if own || (id == 0 && !submenu) {
                continue;
            }
        }
        let children = if submenu && depth < 2 {
            forward(WM_INITMENUPOPUP, WPARAM(info.hSubMenu.0 as usize), LPARAM(position as isize));
            read_items(info.hSubMenu, depth + 1, for_app)
        } else {
            Vec::new()
        };
        if title.is_empty() || (for_app.is_some() && submenu && children.iter().all(|c| c.separator)) {
            // Owner-drawn items without text: only usable in the Windows menu.
            if children.is_empty() || for_app.is_some() {
                continue;
            }
        }
        items.push(MenuItem {
            id,
            title,
            separator: false,
            disabled: info.fState.contains(MFS_DISABLED),
            checked: info.fState.contains(MFS_CHECKED),
            icon: for_app.and_then(|_| crate::icon::data_url(info.hbmpItem)),
            children,
        });
    }
    items
}

/// Drops redundant separators: leading, trailing, and consecutive ones.
fn tidy(items: Vec<MenuItem>) -> Vec<MenuItem> {
    let mut kept: Vec<MenuItem> = Vec::new();
    for mut item in items {
        if item.separator && kept.last().is_none_or(|last| last.separator) {
            continue;
        }
        item.children = tidy(item.children);
        kept.push(item);
    }
    kept.pop_if(|last| last.separator);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delegated_verbs() {
        assert_eq!(delegated("delete"), Some(MenuOutcome::Delete));
        assert_eq!(delegated("Paste"), Some(MenuOutcome::Paste));
        assert_eq!(delegated("RENAME"), Some(MenuOutcome::Rename));
        for other in ["copy", "cut", "properties", "open", ""] {
            assert_eq!(delegated(other), None, "{other}");
        }
    }

    #[test]
    fn titles_lose_only_the_key_marks() {
        assert_eq!(plain_title("&Copy\tCtrl+C"), "Copy");
        assert_eq!(plain_title("R&&D &tools"), "R&D tools");
        assert_eq!(plain_title("cuối&"), "cuối");
    }

    #[test]
    fn extra_separators_are_dropped() {
        let line = || MenuItem { separator: true, ..Default::default() };
        let item = |title: &str| MenuItem { id: 1, title: title.into(), ..Default::default() };
        let kept = tidy(vec![line(), item("a"), line(), line(), item("b"), line()]);
        assert_eq!(kept, vec![item("a"), line(), item("b")]);
        assert!(tidy(vec![line(), line()]).is_empty());
    }
}
