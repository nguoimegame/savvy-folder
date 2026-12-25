//! Luồng STA duy nhất: nhận yêu cầu qua một cửa sổ ẩn, để các hộp thoại do menu mở
//! (Properties...) vẫn được bơm thông điệp trong lúc chờ yêu cầu tiếp theo.

use std::cell::RefCell;
use std::io::{BufRead, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::path::{MIXED_FOLDERS, same_folder};
use sfe_shell::{MenuItem, MenuOutcome, Reply, Request};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{OleFlushClipboard, OleInitialize};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    CMF_CANRENAME, CMF_NORMAL, CMIC_MASK_PTINVOKE, GCS_VERBW, CMINVOKECOMMANDINFO, CMINVOKECOMMANDINFOEX, IContextMenu,
    IContextMenu2, IContextMenu3, ILFree, IShellFolder, SEE_MASK_NOASYNC, SEE_MASK_UNICODE, SHBindToParent,
    SHELLEXECUTEINFOW, SHParseDisplayName, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCSTR, PCWSTR, PSTR, PWSTR, w};

const WM_REQUEST: u32 = WM_APP + 1;
const FIRST_ID: u32 = 1;
const LAST_ID: u32 = 0x7FFF;

/// Lần hỏi menu đầu tiên của tiến trình mới khiến Windows nạp extension kiểu mới (WinRAR,
/// VS Code...) ở nền, và menu lần đó thiếu chúng. Windows không báo lúc nạp xong; đo được
/// 0,5-1 giây, nên chờ dư ra.
const LOAD_TIME: Duration = Duration::from_millis(1500);
static LOAD_STARTED: OnceLock<Instant> = OnceLock::new();

thread_local! {
    /// Menu đang mở, để wndproc chuyển tiếp thông điệp vẽ và nạp menu con cho extension.
    static ACTIVE: RefCell<Option<IContextMenu>> = const { RefCell::new(None) };
}

pub fn run() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = OleInitialize(None);
        let hwnd = create_window().expect("không tạo được cửa sổ");
        let target = hwnd.0 as isize;
        std::thread::spawn(move || read_requests(HWND(target as *mut _)));
        load_extensions(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // Lệnh Copy/Cut để dữ liệu trong tiến trình này; đẩy vào clipboard trước khi thoát.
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
    let reply = match serde_json::from_str::<Request>(line) {
        Ok(request) => handle(hwnd, &request).unwrap_or_else(Reply::Error),
        Err(e) => Reply::Error(SfeError::new(ErrorCode::Invalid, e.to_string())),
    };
    let mut out = std::io::stdout().lock();
    let _ = serde_json::to_writer(&mut out, &reply);
    let _ = out.write_all(b"\n");
    let _ = out.flush();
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
    // Shell chỉ nhận dấu gạch ngược.
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .map(|c| if c == u16::from(b'/') { u16::from(b'\\') } else { c })
        .chain([0])
        .collect();
    let mut pidl = std::ptr::null_mut();
    unsafe { SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut pidl, 0, None) }
        .map_err(|_| SfeError::new(ErrorCode::NotFound, "Không tìm thấy file hoặc thư mục."))?;
    Ok(Pidl(pidl))
}

/// Các đường dẫn phải cùng một thư mục cha: Windows nhận một thư mục và tên các mục con, nên mục
/// của thư mục khác sẽ thành file trùng tên trong thư mục đầu.
fn context_menu(hwnd: HWND, paths: &[PathBuf]) -> Result<IContextMenu, SfeError> {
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

/// Hỏi một menu rồi bỏ đi, chỉ để Windows bắt đầu nạp extension.
fn load_extensions(hwnd: HWND) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = context_menu(hwnd, &[exe]).and_then(|context| fill(&context));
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

/// Như bấm đúp trong File Explorer: chạy bằng chương trình mặc định, trong thư mục chứa file.
fn open(hwnd: HWND, path: &Path) -> Result<Reply, SfeError> {
    // Kiểm tra trước, để mục không còn thì trả lỗi thay vì hiện hộp thoại của Windows.
    parse(path)?;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let file = wide(path);
    let folder = path.parent().map(wide);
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

fn handle(hwnd: HWND, request: &Request) -> Result<Reply, SfeError> {
    if request.open {
        let paths = request.paths();
        let first = paths.first().ok_or_else(|| SfeError::new(ErrorCode::Invalid, "Chưa chọn mục nào."))?;
        return open(hwnd, first);
    }
    wait_for_extensions();
    let context = context_menu(hwnd, &request.paths())?;
    let menu = fill(&context)?;
    ACTIVE.with(|a| *a.borrow_mut() = Some(context.clone()));
    let reply = if request.show { show(hwnd, &context, &menu, request.at) } else { Ok(Reply::Items(read_items(menu.0, 0))) };
    ACTIVE.with(|a| *a.borrow_mut() = None);
    reply
}

fn show(hwnd: HWND, context: &IContextMenu, menu: &Menu, at: Option<(i32, i32)>) -> Result<Reply, SfeError> {
    unsafe {
        let point = match at {
            Some((x, y)) => POINT { x, y },
            None => {
                let mut p = POINT::default();
                GetCursorPos(&mut p).map_err(win_error)?;
                p
            }
        };
        let _ = SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenuEx(menu.0, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, point.x, point.y, hwnd, None).0 as u32;
        if chosen == 0 {
            return Ok(Reply::Outcome(MenuOutcome::Cancelled));
        }
        let verb = (chosen - FIRST_ID) as usize;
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
        context.InvokeCommand((&raw const info).cast::<CMINVOKECOMMANDINFO>()).map_err(win_error)?;
        Ok(Reply::Outcome(MenuOutcome::Invoked))
    }
}

/// Tên chuẩn của lệnh, không phụ thuộc ngôn ngữ. Nhiều extension không đặt tên.
fn verb_of(context: &IContextMenu, id: usize) -> Option<String> {
    let mut name = [0u16; 64];
    // Với `GCS_VERBW` thì chỗ nhận là chuỗi UTF-16, dù kiểu khai báo là byte.
    unsafe { context.GetCommandString(id, GCS_VERBW, None, PSTR(name.as_mut_ptr().cast()), name.len() as u32) }.ok()?;
    let end = name.iter().position(|&c| c == 0)?;
    Some(String::from_utf16_lossy(&name[..end]))
}

fn delegated(verb: &str) -> Option<MenuOutcome> {
    [("delete", MenuOutcome::Delete), ("paste", MenuOutcome::Paste), ("rename", MenuOutcome::Rename)]
        .into_iter()
        .find_map(|(name, outcome)| verb.eq_ignore_ascii_case(name).then_some(outcome))
}

/// Đọc tên các mục, kể cả menu con mà extension chỉ nạp khi được mở.
fn read_items(menu: HMENU, depth: u32) -> Vec<MenuItem> {
    let count = unsafe { GetMenuItemCount(Some(menu)) }.max(0) as u32;
    let mut items = Vec::new();
    for position in 0..count {
        let mut text = [0u16; 260];
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_STRING | MIIM_SUBMENU,
            dwTypeData: PWSTR(text.as_mut_ptr()),
            cch: text.len() as u32,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(menu, position, true, &mut info) }.is_err() {
            continue;
        }
        let title = String::from_utf16_lossy(&text[..info.cch as usize]);
        // Bỏ dấu & đánh phím tắt và phần "\tCtrl+C".
        let title = title.split('\t').next().unwrap_or_default().replace('&', "");
        let children = if !info.hSubMenu.is_invalid() && depth < 2 {
            let lparam = LPARAM(position as isize);
            forward(WM_INITMENUPOPUP, WPARAM(info.hSubMenu.0 as usize), lparam);
            read_items(info.hSubMenu, depth + 1)
        } else {
            Vec::new()
        };
        if !title.is_empty() || !children.is_empty() {
            items.push(MenuItem { title, children });
        }
    }
    items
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
}
