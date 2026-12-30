//! Decodes a picture into a small grayscale copy.

use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode};
use windows::Storage::{FileAccessMode, StorageFile};
use windows::core::HSTRING;

pub(crate) struct Gray {
    /// Size of the original, upright.
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Row by row; length is the size returned by `fit`.
    pub(crate) pixels: Vec<u8>,
}

/// `fit` receives the upright size of the picture and returns the size of the copy. `None` if
/// Windows returns fewer pixels than requested.
pub(crate) fn read(path: &[u16], fit: impl FnOnce(u32, u32) -> (u32, u32)) -> windows::core::Result<Option<Gray>> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from_wide(path))?.join()?;
    let stream = file.OpenAsync(FileAccessMode::Read)?.join()?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    let (width, height) = (decoder.OrientedPixelWidth()?, decoder.OrientedPixelHeight()?);
    let (across, down) = fit(width, height);
    // Windows downscales before applying EXIF rotation, so rotated images must be scaled using their
    // pre-rotation dimensions.
    let turned = width != decoder.PixelWidth()?;
    let transform = BitmapTransform::new()?;
    transform.SetScaledWidth(if turned { down } else { across })?;
    transform.SetScaledHeight(if turned { across } else { down })?;
    transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let colors = decoder
        .GetPixelDataTransformedAsync(BitmapPixelFormat::Rgba8, BitmapAlphaMode::Ignore, &transform, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)?
        .join()?
        .DetachPixelData()?;
    let wanted = across as usize * down as usize;
    if colors.len() < wanted * 4 {
        return Ok(None);
    }
    let pixels = colors.chunks(4).take(wanted).map(|rgb| ((u32::from(rgb[0]) * 299 + u32::from(rgb[1]) * 587 + u32::from(rgb[2]) * 114) / 1000) as u8).collect();
    Ok(Some(Gray { width, height, pixels }))
}
