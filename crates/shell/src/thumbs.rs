//! `sfe-shell-host.exe --thumbs`: ảnh thu nhỏ và icon thật do Windows vẽ. Trình vẽ của app khác
//! chạy ở đây, nên nó lỗi hay treo cũng không kéo app theo.

use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::os::windows::ffi::OsStringExt;

use sfe_shell::{Details, PropsAsk, ThumbReply, ThumbRequest};
use windows::Win32::Foundation::{PROPERTYKEY, SIZE};
use windows::Win32::Storage::EnhancedStorage::{PKEY_Author, PKEY_Image_Dimensions};
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    IShellItem2, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::core::PCWSTR;

use crate::icon;

pub fn run() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { return };
        let mut reply = ThumbReply { png: None, details: None, props: None, error: None };
        if let Ok(request) = serde_json::from_str::<ThumbRequest>(&line) {
            if let Some(change) = &request.props {
                let path = shell_path(&request);
                match change {
                    PropsAsk::Write(wanted) => reply.error = crate::props::set(&path, wanted).err(),
                    PropsAsk::Read => reply.props = crate::props::get(&path),
                }
            } else if request.details {
                reply.details = details(&request);
            } else {
                reply.png = draw(&request);
            }
        }
        let Ok(reply) = serde_json::to_string(&reply) else { return };
        if writeln!(out, "{reply}").and_then(|()| out.flush()).is_err() {
            return;
        }
    }
}

/// Đường dẫn cho Shell, kết thúc bằng 0.
fn shell_path(request: &ThumbRequest) -> Vec<u16> {
    // Shell chỉ nhận dấu gạch ngược.
    OsString::from_wide(&request.path).to_string_lossy().replace('/', "\\").encode_utf16().chain([0]).collect()
}

fn details(request: &ThumbRequest) -> Option<Details> {
    let wide = shell_path(request);
    let item: IShellItem2 = unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }.ok()?;
    let read = |key: &PROPERTYKEY| -> String {
        let Ok(text) = (unsafe { item.GetString(key) }) else { return String::new() };
        let value = unsafe { text.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(text.0.cast())) };
        // Windows chèn dấu định hướng chữ vào số đo.
        value.chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}')).collect()
    };
    Some(Details { dimensions: read(&PKEY_Image_Dimensions), author: read(&PKEY_Author) })
}

fn draw(request: &ThumbRequest) -> Option<String> {
    let wide = shell_path(request);
    let factory: IShellItemImageFactory = unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }.ok()?;
    let size = SIZE { cx: request.size, cy: request.size };
    let flags = if request.icon_only { SIIGBF_ICONONLY } else { SIIGBF_RESIZETOFIT };
    let bitmap = unsafe { factory.GetImage(size, flags) }.ok()?;
    let png = icon::data_url_up_to(bitmap, 512);
    let _ = unsafe { DeleteObject(bitmap.into()) };
    png
}
