//! Cloud storage websites shown over the main pane.
//!
//! Such sites forbid iframes and the main webview has no network, so each site gets a borderless
//! child window with its own webview and browser profile. Websites are untrusted: see `is_app`.

use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};

use serde::Deserialize;
use sfe_core::error::{ErrorCode, SfeError};
use tauri::http::{Response, StatusCode};
use tauri::webview::{NewWindowFeatures, NewWindowResponse};
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const APP: &str = "main";
/// Windows opened by a website: this and a number.
const POPUP: &str = "web-window-";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Site {
    Google,
    Onedrive,
    Dropbox,
    Mega,
    Terabox,
}

impl Site {
    /// In declaration order: `SITES` is indexed by it.
    const ALL: [Self; 5] = [Self::Google, Self::Onedrive, Self::Dropbox, Self::Mega, Self::Terabox];

    fn name(self) -> &'static str {
        match self {
            Self::Google => "Google Drive",
            Self::Onedrive => "OneDrive",
            Self::Dropbox => "Dropbox",
            Self::Mega => "MEGA",
            Self::Terabox => "TeraBox",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Google => "web-google",
            Self::Onedrive => "web-onedrive",
            Self::Dropbox => "web-dropbox",
            Self::Mega => "web-mega",
            Self::Terabox => "web-terabox",
        }
    }

    fn start(self) -> Url {
        let url = match self {
            Self::Google => "https://drive.google.com/drive/my-drive",
            Self::Onedrive => "https://onedrive.live.com/login",
            Self::Dropbox => "https://www.dropbox.com/home",
            Self::Mega => "https://mega.nz/fm",
            Self::Terabox => "https://www.terabox.com/main",
        };
        url.parse().expect("địa chỉ là hằng số hợp lệ")
    }
}

/// Physical pixels, relative to the main window.
#[derive(Deserialize)]
pub struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    /// Corner radius of the main pane.
    radius: i32,
}

/// Only the app's own page may call commands or read `sfe-file` and `sfe-ext`.
pub(crate) fn is_app(webview: &str) -> bool {
    webview == APP
}

pub(crate) fn refused() -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = StatusCode::FORBIDDEN;
    response
}

fn failed(e: tauri::Error) -> SfeError {
    SfeError::new(ErrorCode::Io, e.to_string())
}

/// Links handed to another program; WebView2 asks the user first.
fn external(url: &Url) -> bool {
    matches!(url.scheme(), "ms-word" | "ms-excel" | "ms-powerpoint" | "mailto")
}

/// `about:` and `blob:` carry no address of their own: sites use them for pop-ups and downloads.
/// Plain `http` serves links in documents, but never this PC: custom protocols live on `localhost`.
fn allowed(url: &Url) -> bool {
    match url.scheme() {
        "https" | "about" | "blob" => true,
        "http" => url.host_str().is_some_and(|host| host != "localhost" && !host.ends_with(".localhost")),
        _ => external(url),
    }
}

/// Opens a site's new window as one of the app's own, so it outlives the main window: an unsaved
/// document must not vanish with it.
fn popup(app: &AppHandle, opener: &str, url: &Url, features: NewWindowFeatures) -> NewWindowResponse<tauri::Wry> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    if external(url) {
        // Would leave an empty window behind, so the page that asked hands it over instead.
        if let Some(window) = app.get_webview_window(opener) {
            let _ = window.navigate(url.clone());
        }
        return NewWindowResponse::Deny;
    }
    if !allowed(url) {
        return NewWindowResponse::Deny;
    }
    let label = format!("{POPUP}{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let (handle, me) = (app.clone(), label.clone());
    // WebView2 loads the address itself once it receives the window.
    let blank = WebviewUrl::External("about:blank".parse().expect("địa chỉ là hằng số hợp lệ"));
    WebviewWindowBuilder::new(app, label, blank)
        .title(url.host_str().unwrap_or("SavvyFolder"))
        .inner_size(1200.0, 800.0)
        .window_features(features)
        .disable_drag_drop_handler()
        .on_navigation(allowed)
        .on_new_window(move |url, features| popup(&handle, &me, &url, features))
        // There is no address bar, so the title names the real host.
        .on_document_title_changed(|window, title| {
            let host = window.url().ok().and_then(|url| url.host_str().map(str::to_owned));
            let _ = window.set_title(&host.map_or(title.clone(), |host| format!("{title} - {host}")));
        })
        .build()
        .map_or(NewWindowResponse::Deny, |window| {
            // Already on the window's own thread, which subclassing requires.
            if let Ok(hwnd) = window.hwnd() {
                unsafe { SetWindowSubclass(hwnd.0, close_when_empty, SUBCLASS, 0) };
            }
            NewWindowResponse::Create { window }
        })
}

/// When a page calls `window.close()`, wry destroys only the webview and leaves an empty window.
/// Close that too: sign-in pop-ups rely on it.
unsafe extern "system" fn close_when_empty(window: *mut c_void, message: u32, wparam: usize, lparam: isize, _: usize, _: usize) -> isize {
    unsafe {
        // Deeper windows, such as the browser's own, report here as well.
        if message == WM_PARENTNOTIFY && wparam & 0xffff == WM_DESTROY && GetParent(lparam as *mut c_void) == window {
            PostMessageW(window, WM_CLOSE, 0, 0);
        } else if message == WM_NCDESTROY {
            RemoveWindowSubclass(window, close_when_empty, SUBCLASS);
        }
        DefSubclassProc(window, message, wparam, lparam)
    }
}

fn pages(app: &AppHandle) -> impl Iterator<Item = WebviewWindow> {
    app.webview_windows().into_values().filter(|window| !is_app(window.label()))
}

/// Names of the open websites. A window opened by one goes by its host.
pub(crate) fn open_names(app: &AppHandle) -> Vec<String> {
    let name = |window: WebviewWindow| match Site::ALL.iter().find(|site| site.label() == window.label()) {
        Some(site) => site.name().to_owned(),
        None => window.url().ok().and_then(|url| url.host_str().map(str::to_owned)).unwrap_or_else(|| "web".to_owned()),
    };
    let mut names: Vec<_> = pages(app).map(name).collect();
    names.sort();
    names.dedup();
    names
}

pub(crate) fn close_all(app: &AppHandle) {
    for window in pages(app) {
        let _ = window.destroy();
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowPos(window: *mut c_void, after: *mut c_void, x: i32, y: i32, width: i32, height: i32, flags: u32) -> i32;
    fn SetWindowRgn(window: *mut c_void, region: *mut c_void, redraw: i32) -> i32;
    fn ShowWindow(window: *mut c_void, command: i32) -> i32;
    fn GetFocus() -> *mut c_void;
    fn SetFocus(window: *mut c_void) -> *mut c_void;
    fn IsChild(parent: *mut c_void, window: *mut c_void) -> i32;
    fn IsWindowVisible(window: *mut c_void) -> i32;
    fn GetParent(window: *mut c_void) -> *mut c_void;
    fn PostMessageW(window: *mut c_void, message: u32, wparam: usize, lparam: isize) -> i32;
}

type Subclass = unsafe extern "system" fn(*mut c_void, u32, usize, isize, usize, usize) -> isize;

#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(window: *mut c_void, procedure: Subclass, id: usize, data: usize) -> i32;
    fn RemoveWindowSubclass(window: *mut c_void, procedure: Subclass, id: usize) -> i32;
    fn DefSubclassProc(window: *mut c_void, message: u32, wparam: usize, lparam: isize) -> isize;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateRoundRectRgn(left: i32, top: i32, right: i32, bottom: i32, width: i32, height: i32) -> *mut c_void;
}

const HWND_TOP: *mut c_void = std::ptr::null_mut();
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;
const SW_HIDE: i32 = 0;
const WM_DESTROY: usize = 0x0002;
const WM_CLOSE: u32 = 0x0010;
const WM_PARENTNOTIFY: u32 = 0x0210;
const WM_ACTIVATE: u32 = 0x0006;
const WM_NCDESTROY: u32 = 0x0082;
const WA_INACTIVE: usize = 0;
const WA_ACTIVE: usize = 1;
const SUBCLASS: usize = 0x5346_4557;

/// Site windows, in `Site` order; null while closed.
static SITES: [AtomicPtr<c_void>; Site::ALL.len()] = [const { AtomicPtr::new(std::ptr::null_mut()) }; Site::ALL.len()];

/// On return to the app, Windows focuses the main window, which passes focus to the app's own page.
/// Give it back to the website that had it. A click (`WA_CLICKACTIVE`) picks its own target.
unsafe extern "system" fn keep_focus(window: *mut c_void, message: u32, wparam: usize, lparam: isize, _: usize, _: usize) -> isize {
    static HAD: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    unsafe {
        match (message, wparam & 0xffff) {
            (WM_ACTIVATE, WA_INACTIVE) => {
                let focus = GetFocus();
                let site = SITES.iter().map(|s| s.load(Ordering::SeqCst)).find(|&s| !s.is_null() && (s == focus || IsChild(s, focus) != 0));
                HAD.store(site.unwrap_or_default(), Ordering::SeqCst);
            }
            (WM_ACTIVATE, WA_ACTIVE) => {
                let had = HAD.swap(std::ptr::null_mut(), Ordering::SeqCst);
                if !had.is_null() && SITES.iter().any(|s| s.load(Ordering::SeqCst) == had) && IsWindowVisible(had) != 0 {
                    SetFocus(had);
                    return 0;
                }
            }
            (WM_NCDESTROY, _) => {
                RemoveWindowSubclass(window, keep_focus, SUBCLASS);
            }
            _ => {}
        }
        DefSubclassProc(window, message, wparam, lparam)
    }
}

fn build(app: &AppHandle, site: Site) -> Result<WebviewWindow, SfeError> {
    let main = app.get_webview_window(APP).ok_or_else(|| SfeError::new(ErrorCode::Io, "Không thấy cửa sổ chính."))?;
    // Browser arguments differ from the main webview, so WebView2 requires a separate profile.
    let profile = app.path().app_local_data_dir().map_err(failed)?.join("web");
    let owner = main.hwnd().map_err(failed)?;
    let handle = app.clone();
    let window = WebviewWindowBuilder::new(app, site.label(), WebviewUrl::External(site.start()))
        .parent_raw(owner)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .visible(false)
        .data_directory(profile)
        // The default also turns SmartScreen off; these are untrusted websites.
        .additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI")
        // Lets files be dropped onto the website.
        .disable_drag_drop_handler()
        .on_navigation(allowed)
        .on_new_window(move |url, features| popup(&handle, site.label(), &url, features))
        .build()
        .map_err(failed)?;
    SITES[site as usize].store(window.hwnd().map_err(failed)?.0, Ordering::SeqCst);
    // Subclassing only works on the window's own thread. Repeating it changes nothing.
    let owner = owner.0 as usize;
    main.run_on_main_thread(move || unsafe {
        SetWindowSubclass(owner as *mut c_void, keep_focus, SUBCLASS, 0);
    })
    .map_err(failed)?;
    Ok(window)
}

/// The site's window, or `None` if absent. Closing happens on the event loop, so for a moment a
/// closed window is still listed but has no handle; wait for it to go.
fn find(app: &AppHandle, site: Site) -> Option<*mut c_void> {
    for _ in 0..100 {
        match app.get_webview_window(site.label())?.hwnd() {
            Ok(handle) => return Some(handle.0),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(10)),
        }
    }
    None
}

/// Building a window inside a synchronous command deadlocks on Windows, hence `async`.
#[tauri::command(async)]
pub fn web_show(app: AppHandle, site: Site, area: Area) -> Result<(), SfeError> {
    // Two calls may arrive while the first is still building.
    static BUILDING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = sfe_core::sync::lock(&BUILDING);
    let handle = match find(&app, site) {
        Some(handle) => handle,
        None => build(&app, site)?.hwnd().map_err(failed)?.0,
    };
    let Area { x, y, width, height, radius } = area;
    let (width, height) = (width.max(1), height.max(1));
    // Windows owns the region afterwards. Its right and bottom edges are exclusive.
    unsafe { SetWindowRgn(handle, CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2), 1) };
    // On top of the main webview, which is a sibling window.
    if unsafe { SetWindowPos(handle, HWND_TOP, x, y, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW) } == 0 {
        return Err(SfeError::from_io(&std::io::Error::last_os_error()));
    }
    Ok(())
}

#[tauri::command(async)]
pub fn web_hide(app: AppHandle, site: Site) -> Result<(), SfeError> {
    if let Some(handle) = find(&app, site) {
        unsafe { ShowWindow(handle, SW_HIDE) };
    }
    Ok(())
}

#[tauri::command(async)]
pub fn web_close(app: AppHandle, site: Site) -> Result<(), SfeError> {
    SITES[site as usize].store(std::ptr::null_mut(), Ordering::SeqCst);
    app.get_webview_window(site.label()).map_or(Ok(()), |window| window.destroy().map_err(failed))
}

#[tauri::command(async)]
pub fn web_reload(app: AppHandle, site: Site) -> Result<(), SfeError> {
    app.get_webview_window(site.label()).map_or(Ok(()), |window| window.reload().map_err(failed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn websites_are_not_the_app() {
        assert!(is_app("main"));
        for (i, site) in Site::ALL.into_iter().enumerate() {
            assert_eq!(site as usize, i);
            assert!(!is_app(site.label()));
            assert!(allowed(&site.start()));
        }
        assert_eq!(refused().status(), StatusCode::FORBIDDEN);
    }

    #[test]
    fn websites_open_pages_and_office_but_nothing_local() {
        for bad in ["file:///C:/Windows/win.ini", "http://sfe-file.localhost/1/2", "http://localhost/", "ms-settings:", "search-ms:query=x"] {
            assert!(!allowed(&bad.parse().unwrap()), "{bad}");
        }
        for page in ["https://docs.google.com/", "http://example.com/"] {
            let url = page.parse().unwrap();
            assert!(allowed(&url) && !external(&url), "{page}");
        }
        for program in ["ms-word:ofe|u|https://d.docs.live.net/a.docx", "mailto:a@example.com"] {
            let url = program.parse().unwrap();
            assert!(allowed(&url) && external(&url), "{program}");
        }
    }
}
