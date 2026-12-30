//! Reads and writes title, tags, rating, and comments via the Windows property system.

use sfe_core::error::{ErrorCode, SfeError};
use sfe_shell::Props;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Storage::EnhancedStorage::{PKEY_Comment, PKEY_Keywords, PKEY_Rating, PKEY_Title};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::StructuredStorage::{InitPropVariantFromStringAsVector, PROPVARIANT, PropVariantToStringAlloc};
use windows::Win32::UI::Shell::PropertiesSystem::{
    GPS_DEFAULT, GPS_READWRITE, IPropertyStore, SHGetPropertyStoreFromParsingName,
};
use windows::core::{HSTRING, PCWSTR};

/// Star count 0..5 ↔ 0..99 value stored by Windows.
const RATINGS: [u32; 6] = [0, 1, 25, 50, 75, 99];

fn failed(e: windows::core::Error) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Loại file này không nhận thuộc tính đó, hoặc file đang bị khóa: {}", e.message()))
}

fn store(path: &[u16], write: bool) -> windows::core::Result<IPropertyStore> {
    let flags = if write { GPS_READWRITE } else { GPS_DEFAULT };
    unsafe { SHGetPropertyStoreFromParsingName(PCWSTR(path.as_ptr()), None, flags) }
}

fn read(store: &IPropertyStore, key: &PROPERTYKEY) -> String {
    let Ok(value) = (unsafe { store.GetValue(key) }) else { return String::new() };
    let Ok(text) = (unsafe { PropVariantToStringAlloc(&value) }) else { return String::new() };
    let out = unsafe { text.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(text.0.cast())) };
    out
}

pub fn get(path: &[u16]) -> Option<Props> {
    let store = store(path, false).ok()?;
    let rating: u32 = read(&store, &PKEY_Rating).parse().unwrap_or(0);
    let stars = RATINGS.iter().rposition(|&least| rating >= least).unwrap_or(0) as u32;
    Some(Props { title: read(&store, &PKEY_Title), tags: read(&store, &PKEY_Keywords), stars, comment: read(&store, &PKEY_Comment) })
}

/// Only writes values that differ from current ones, so files that reject one property can still
/// update the others.
pub fn set(path: &[u16], wanted: &Props) -> Result<(), SfeError> {
    let now = get(path).unwrap_or_default();
    let store = store(path, true).map_err(failed)?;
    let put = |key: &PROPERTYKEY, value: PROPVARIANT| unsafe { store.SetValue(key, &value) }.map_err(failed);
    let text = |s: &str| if s.is_empty() { PROPVARIANT::default() } else { PROPVARIANT::from(s) };
    if now.title != wanted.title {
        put(&PKEY_Title, text(&wanted.title))?;
    }
    if now.tags != wanted.tags {
        let tags = if wanted.tags.trim().is_empty() {
            PROPVARIANT::default()
        } else {
            unsafe { InitPropVariantFromStringAsVector(&HSTRING::from(wanted.tags.as_str())) }.map_err(failed)?
        };
        put(&PKEY_Keywords, tags)?;
    }
    if now.stars != wanted.stars {
        let stars = RATINGS[wanted.stars.min(5) as usize];
        put(&PKEY_Rating, if stars == 0 { PROPVARIANT::default() } else { PROPVARIANT::from(stars) })?;
    }
    if now.comment != wanted.comment {
        put(&PKEY_Comment, text(&wanted.comment))?;
    }
    unsafe { store.Commit() }.map_err(failed)
}
