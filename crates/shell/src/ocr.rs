//! Reads text in images using built-in Windows OCR, printing one line per image.

use sfe_shell::OcrText;
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Graphics::Imaging::BitmapDecoder;
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{IRandomAccessStream, InMemoryRandomAccessStream};
use windows::Storage::{FileAccessMode, StorageFile};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::{HSTRING, Interface};

use crate::stdio;

fn read(engine: &OcrEngine, path: &[u16]) -> windows::core::Result<String> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from_wide(path))?.join()?;
    let pdf = String::from_utf16_lossy(path).to_lowercase().ends_with(".pdf");
    let stream = if pdf { first_page(&file)? } else { file.OpenAsync(FileAccessMode::Read)?.join()? };
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    // Skip images larger than the engine's limit: downscaling before OCR often gives wrong results.
    let most = OcrEngine::MaxImageDimension()?;
    if decoder.PixelWidth()? > most || decoder.PixelHeight()? > most {
        return Ok(String::new());
    }
    let bitmap = decoder.GetSoftwareBitmapAsync()?.join()?;
    // `Text()` joins all lines into one; name suggestions need to know which line is the heading.
    let lines = engine.RecognizeAsync(&bitmap)?.join()?.Lines()?;
    let lines: Vec<String> = lines.into_iter().filter_map(|line| Some(line.Text().ok()?.to_string_lossy())).collect();
    Ok(lines.join("\n"))
}

/// Renders the first page of a PDF to an image sharp enough to read text.
fn first_page(file: &StorageFile) -> windows::core::Result<IRandomAccessStream> {
    let page = PdfDocument::LoadFromFileAsync(file)?.join()?.GetPage(0)?;
    let options = PdfPageRenderOptions::new()?;
    options.SetDestinationWidth(1600.min(OcrEngine::MaxImageDimension()?))?;
    let size = page.Size()?;
    // Scale down unusually tall pages to fit within the height limit.
    if size.Height > size.Width * 1.5 {
        options.SetDestinationHeight(2200.min(OcrEngine::MaxImageDimension()?))?;
        options.SetDestinationWidth((2200.0 * size.Width / size.Height) as u32)?;
    }
    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?.join()?;
    stream.Seek(0)?;
    stream.cast()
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
