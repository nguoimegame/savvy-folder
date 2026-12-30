//! Google Drive and OneDrive websites shown over the main pane.
//!
//! Both sites forbid iframes and the main webview has no network, so each site gets a borderless
//! child window with its own webview and browser profile. Websites are untrusted: see `is_app`.

use std::ffi::c_void;

use serde::Deserialize;
use sfe_core::error::{ErrorCode, SfeError};
use tauri::http::{Response, StatusCode};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const APP: &str = "main";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Site {
    Google,
    Onedrive,
}

impl Site {
    fn label(self) -> &'static str {
        match self {
            Self::Google => "web-google",
            Self::Onedrive => "web-onedrive",
        }
    }

    fn start(self) -> Url {
        let url = match self {
            Self::Google => "https://drive.google.com/drive/my-drive",
            Self::Onedrive => "https://onedrive.live.com/login",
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

/// `about:` and `blob:` carry no address of their own: sites use them for pop-ups and downloads.
fn allowed(url: &Url) -> bool {
    matches!(url.scheme(), "https" | "about" | "blob")
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowPos(window: *mut c_void, after: *mut c_void, x: i32, y: i32, width: i32, height: i32, flags: u32) -> i32;
    fn SetWindowRgn(window: *mut c_void, region: *mut c_void, redraw: i32) -> i32;
    fn ShowWindow(window: *mut c_void, command: i32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateRoundRectRgn(left: i32, top: i32, right: i32, bottom: i32, width: i32, height: i32) -> *mut c_void;
}

const HWND_TOP: *mut c_void = std::ptr::null_mut();
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;
const SW_HIDE: i32 = 0;

fn build(app: &AppHandle, site: Site) -> Result<WebviewWindow, SfeError> {
    let main = app.get_webview_window(APP).ok_or_else(|| SfeError::new(ErrorCode::Io, "Không thấy cửa sổ chính."))?;
    // Browser arguments differ from the main webview, so WebView2 requires a separate profile.
    let profile = app.path().app_local_data_dir().map_err(failed)?.join("web");
    WebviewWindowBuilder::new(app, site.label(), WebviewUrl::External(site.start()))
        .parent_raw(main.hwnd().map_err(failed)?)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .visible(false)
        .data_directory(profile)
        // Lets files be dropped onto the website.
        .disable_drag_drop_handler()
        .on_navigation(allowed)
        .on_new_window(|url, _| if allowed(&url) { NewWindowResponse::Allow } else { NewWindowResponse::Deny })
        .build()
        .map_err(failed)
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
        for site in [Site::Google, Site::Onedrive] {
            assert!(!is_app(site.label()));
            assert!(allowed(&site.start()));
        }
        assert_eq!(refused().status(), StatusCode::FORBIDDEN);
    }

    #[test]
    fn only_https_pages_are_opened() {
        for bad in ["http://drive.google.com/", "file:///C:/Windows/win.ini", "http://sfe-file.localhost/1/2", "ms-settings:"] {
            assert!(!allowed(&bad.parse().unwrap()), "{bad}");
        }
    }
}
