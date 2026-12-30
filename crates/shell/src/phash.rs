//! Computes image fingerprints: downscales to 9x8 and compares brightness, printing one line per
//! image.

use sfe_core::similar::{Print, dhash};
use sfe_shell::Hashed;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode};
use windows::Storage::{FileAccessMode, StorageFile};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::HSTRING;

use crate::stdio;

fn print_of(path: &[u16]) -> windows::core::Result<Option<Print>> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from_wide(path))?.join()?;
    let stream = file.OpenAsync(FileAccessMode::Read)?.join()?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    let (width, height) = (decoder.OrientedPixelWidth()?, decoder.OrientedPixelHeight()?);
    // Windows downscales before applying EXIF rotation, so rotated images must be scaled using their
    // pre-rotation dimensions.
    let turned = width != decoder.PixelWidth()?;
    let transform = BitmapTransform::new()?;
    transform.SetScaledWidth(if turned { 8 } else { 9 })?;
    transform.SetScaledHeight(if turned { 9 } else { 8 })?;
    transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let pixels = decoder
        .GetPixelDataTransformedAsync(BitmapPixelFormat::Rgba8, BitmapAlphaMode::Ignore, &transform, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)?
        .join()?
        .DetachPixelData()?;
    let mut gray = [0u8; 72];
    if pixels.len() < gray.len() * 4 {
        return Ok(None);
    }
    for (to, rgb) in gray.iter_mut().zip(pixels.chunks(4)) {
        *to = ((u32::from(rgb[0]) * 299 + u32::from(rgb[1]) * 587 + u32::from(rgb[2]) * 114) / 1000) as u8;
    }
    Ok(Some(Print { hash: dhash(&gray), width, height }))
}

pub fn run() {
    let Ok(images) = stdio::request::<Vec<Vec<u16>>>() else { return };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    for path in images {
        let print = print_of(&path).ok().flatten();
        stdio::reply(&Hashed { path, print }).ok();
    }
}
