//! Convert and resize images using Windows codecs, writing each result to a new file.

use std::io::Write;
use std::path::{Path, PathBuf};

use sfe_shell::{ImageDone, ImageJob, wide};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
    ColorManagementMode, ExifOrientationMode,
};
use windows::Storage::{FileAccessMode, StorageFile};
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::{Error, HRESULT, HSTRING};

use crate::stdio;

fn convert(source: &[u16], target: &Path, job: &ImageJob) -> windows::core::Result<()> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from_wide(source))?.join()?;
    let decoder = BitmapDecoder::CreateAsync(&file.OpenAsync(FileAccessMode::Read)?.join()?)?.join()?;
    // Dimensions after EXIF rotation so portrait photos are not scaled along the wrong side.
    let (width, height) = (decoder.OrientedPixelWidth()?, decoder.OrientedPixelHeight()?);
    let longest = width.max(height);
    let scale = if job.max_side > 0 && longest > job.max_side { f64::from(job.max_side) / f64::from(longest) } else { 1.0 };
    let sized = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    let transform = BitmapTransform::new()?;
    // Scaled dimensions are computed on the unrotated image.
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
    // `create_new`: never overwrite an existing file.
    let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(target).map_err(|_| Error::from(HRESULT(-1)))?;
    if out.write_all(&bytes).is_err() {
        drop(out);
        let _ = std::fs::remove_file(target);
        return Err(Error::from(HRESULT(-1)));
    }
    Ok(())
}

/// Unused destination name next to the original image.
fn target(source: &Path, format: &str) -> PathBuf {
    let dir = source.parent().unwrap_or(source);
    let stem = source.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    dir.join(sfe_core::fileop::free_name(dir, &stem, &format!(".{format}")))
}

pub fn run() {
    let Ok(job) = stdio::request::<ImageJob>() else { return };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    for source in &job.sources {
        let to = target(&wide::decode(source), &job.format);
        let made = convert(source, &to, &job).is_ok().then(|| wide::encode(&to));
        stdio::reply(&ImageDone { made }).ok();
    }
}
