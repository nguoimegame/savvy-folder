//! Đọc chữ trong ảnh bằng OCR có sẵn của Windows, mỗi ảnh in một dòng.

use sfe_shell::OcrText;
use windows::Graphics::Imaging::BitmapDecoder;
use windows::Media::Ocr::OcrEngine;
use windows::Storage::{FileAccessMode, StorageFile};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::HSTRING;

use crate::stdio;

fn read(engine: &OcrEngine, path: &[u16]) -> windows::core::Result<String> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from_wide(path))?.join()?;
    let stream = file.OpenAsync(FileAccessMode::Read)?.join()?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    // Ảnh lớn hơn mức engine nhận thì bỏ: thu nhỏ rồi đọc hay sai.
    let most = OcrEngine::MaxImageDimension()?;
    if decoder.PixelWidth()? > most || decoder.PixelHeight()? > most {
        return Ok(String::new());
    }
    let bitmap = decoder.GetSoftwareBitmapAsync()?.join()?;
    Ok(engine.RecognizeAsync(&bitmap)?.join()?.Text()?.to_string_lossy())
}

pub fn run() {
    let Ok(images) = stdio::request::<Vec<Vec<u16>>>() else { return };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() else { std::process::exit(1) };
    for path in images {
        let text = read(&engine, &path).unwrap_or_default();
        stdio::reply(&OcrText { path, text }).ok();
    }
}
