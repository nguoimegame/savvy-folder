//! Đọc chữ trong ảnh bằng OCR có sẵn của Windows, mỗi ảnh in một dòng.

use std::io::{BufRead, Write};

use sfe_shell::OcrText;
use windows::Graphics::Imaging::BitmapDecoder;
use windows::Media::Ocr::OcrEngine;
use windows::Storage::{FileAccessMode, StorageFile};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::HSTRING;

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
    let mut line = String::new();
    if std::io::stdin().lock().read_line(&mut line).is_err() {
        return;
    }
    let Ok(images) = serde_json::from_str::<Vec<Vec<u16>>>(&line) else { return };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() else { std::process::exit(1) };
    let mut out = std::io::stdout().lock();
    for path in images {
        let text = read(&engine, &path).unwrap_or_default();
        serde_json::to_writer(&mut out, &OcrText { path, text }).ok();
        out.write_all(b"\n").ok();
        out.flush().ok();
    }
}
