//! `sfe-shell-host.exe --thumbs`: real thumbnails and icons drawn by Windows. Third-party
//! renderers run here so crashes or hangs cannot take the app down.

use std::io::BufRead;

use sfe_shell::{Details, ThumbAsk, ThumbReply, ThumbRequest, wide};
use windows::Win32::Foundation::{PROPERTYKEY, SIZE};
use windows::Win32::Storage::EnhancedStorage::{PKEY_Author, PKEY_Image_Dimensions};
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    IShellItem2, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::core::PCWSTR;

use crate::{icon, stdio};

pub fn run() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { return };
        let reply = stdio::parse(&line).map_or(ThumbReply::Image(None), answer);
        if stdio::reply(&reply).is_err() {
            return;
        }
    }
}

fn answer(request: ThumbRequest) -> ThumbReply {
    let path = wide::encode_shell(&wide::decode(&request.path));
    match request.ask {
        ThumbAsk::Image { size, icon_only } => ThumbReply::Image(draw(&path, size, icon_only)),
        ThumbAsk::Details => ThumbReply::Details(details(&path)),
        ThumbAsk::ReadProps => ThumbReply::Props(crate::props::get(&path)),
        ThumbAsk::WriteProps(wanted) => ThumbReply::Written(crate::props::set(&path, &wanted)),
    }
}

fn details(path: &[u16]) -> Option<Details> {
    let item: IShellItem2 = unsafe { SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None) }.ok()?;
    let read = |key: &PROPERTYKEY| -> String {
        let Ok(text) = (unsafe { item.GetString(key) }) else { return String::new() };
        let value = unsafe { text.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(text.0.cast())) };
        // Windows inserts directional formatting marks into dimension strings.
        value.chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}')).collect()
    };
    Some(Details { dimensions: read(&PKEY_Image_Dimensions), author: read(&PKEY_Author) })
}

fn draw(path: &[u16], size: i32, icon_only: bool) -> Option<String> {
    let factory: IShellItemImageFactory = unsafe { SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None) }.ok()?;
    let size = SIZE { cx: size, cy: size };
    let flags = if icon_only { SIIGBF_ICONONLY } else { SIIGBF_RESIZETOFIT };
    let bitmap = unsafe { factory.GetImage(size, flags) }.ok()?;
    let png = icon::data_url_up_to(bitmap, 512);
    let _ = unsafe { DeleteObject(bitmap.into()) };
    png
}
