//! `sfe-shell-host.exe --thumbs`: ảnh thu nhỏ và icon thật do Windows vẽ. Trình vẽ của app khác
//! chạy ở đây, nên nó lỗi hay treo cũng không kéo app theo.

use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::os::windows::ffi::OsStringExt;

use sfe_shell::{ThumbReply, ThumbRequest};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::core::PCWSTR;

use crate::icon;

pub fn run() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { return };
        let png = serde_json::from_str::<ThumbRequest>(&line).ok().and_then(|r| draw(&r));
        let Ok(reply) = serde_json::to_string(&ThumbReply { png }) else { return };
        if writeln!(out, "{reply}").and_then(|()| out.flush()).is_err() {
            return;
        }
    }
}

fn draw(request: &ThumbRequest) -> Option<String> {
    // Shell chỉ nhận dấu gạch ngược.
    let wide: Vec<u16> = OsString::from_wide(&request.path)
        .to_string_lossy()
        .replace('/', "\\")
        .encode_utf16()
        .chain([0])
        .collect();
    let factory: IShellItemImageFactory = unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }.ok()?;
    let size = SIZE { cx: request.size, cy: request.size };
    let flags = if request.icon_only { SIIGBF_ICONONLY } else { SIIGBF_RESIZETOFIT };
    let bitmap = unsafe { factory.GetImage(size, flags) }.ok()?;
    let png = icon::data_url_up_to(bitmap, 512);
    let _ = unsafe { DeleteObject(bitmap.into()) };
    png
}
