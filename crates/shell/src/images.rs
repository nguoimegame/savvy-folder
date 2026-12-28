//! Đổi định dạng và cỡ ảnh bằng bộ giải mã của Windows, mỗi ảnh ra một file mới.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use sfe_shell::{ImageDone, ImageJob};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
    ColorManagementMode, ExifOrientationMode,
};
use windows::Storage::{FileAccessMode, StorageFile};
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::{Error, HRESULT, HSTRING};

fn convert(source: &[u16], target: &Path, job: &ImageJob) -> windows::core::Result<()> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from_wide(source))?.join()?;
    let decoder = BitmapDecoder::CreateAsync(&file.OpenAsync(FileAccessMode::Read)?.join()?)?.join()?;
    // Cỡ sau khi đã xoay theo EXIF, để ảnh chụp dọc không bị thu sai cạnh.
    let (width, height) = (decoder.OrientedPixelWidth()?, decoder.OrientedPixelHeight()?);
    let longest = width.max(height);
    let scale = if job.max_side > 0 && longest > job.max_side { f64::from(job.max_side) / f64::from(longest) } else { 1.0 };
    let sized = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    let transform = BitmapTransform::new()?;
    // Kích thước thu nhỏ tính trên ảnh chưa xoay.
    transform.SetScaledWidth(sized(decoder.PixelWidth()?))?;
    transform.SetScaledHeight(sized(decoder.PixelHeight()?))?;
    transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let jpeg = job.format == "jpg";
    let alpha = if jpeg { BitmapAlphaMode::Ignore } else { BitmapAlphaMode::Straight };
    let pixels = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            alpha,
            &transform,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::ColorManageToSRgb,
        )?
        .join()?
        .DetachPixelData()?;
    let memory = InMemoryRandomAccessStream::new()?;
    let id = match job.format.as_str() {
        "jpg" => BitmapEncoder::JpegEncoderId()?,
        "png" => BitmapEncoder::PngEncoderId()?,
        _ => BitmapEncoder::BmpEncoderId()?,
    };
    let encoder = BitmapEncoder::CreateAsync(id, &memory)?.join()?;
    encoder.SetPixelData(BitmapPixelFormat::Bgra8, alpha, sized(width), sized(height), 96.0, 96.0, &pixels)?;
    encoder.FlushAsync()?.join()?;
    let size = u32::try_from(memory.Size()?).map_err(|_| Error::from(HRESULT(-1)))?;
    let reader = DataReader::CreateDataReader(&memory.GetInputStreamAt(0)?)?;
    reader.LoadAsync(size)?.join()?;
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    // `create_new`: không bao giờ ghi đè file đã có.
    let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(target).map_err(|_| Error::from(HRESULT(-1)))?;
    if out.write_all(&bytes).is_err() {
        drop(out);
        let _ = std::fs::remove_file(target);
        return Err(Error::from(HRESULT(-1)));
    }
    Ok(())
}

/// Tên đích chưa ai dùng, cạnh ảnh gốc.
fn target(source: &Path, format: &str) -> PathBuf {
    let dir = source.parent().unwrap_or(source);
    let stem = source.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    dir.join(sfe_core::fileop::free_name(dir, &stem, &format!(".{format}")))
}

pub fn run() {
    let mut line = String::new();
    if std::io::stdin().lock().read_line(&mut line).is_err() {
        return;
    }
    let Ok(job) = serde_json::from_str::<ImageJob>(&line) else { return };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut out = std::io::stdout().lock();
    for source in &job.sources {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let path = PathBuf::from(std::ffi::OsString::from_wide(source));
        let to = target(&path, &job.format);
        let made = convert(source, &to, &job).is_ok().then(|| to.as_os_str().encode_wide().collect());
        serde_json::to_writer(&mut out, &ImageDone { made }).ok();
        out.write_all(b"\n").ok();
        out.flush().ok();
    }
}
