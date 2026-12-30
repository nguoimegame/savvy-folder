//! Convert a Windows menu item icon to a PNG image for the UI to render.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, GetDIBits, GetObjectW, HBITMAP, ReleaseDC,
};

/// Menu icons are 16-64 px; anything larger is not an icon.
const LARGEST: i32 = 128;

/// `None` if missing or unreadable: the command still works without an icon.
pub fn data_url(bitmap: HBITMAP) -> Option<String> {
    data_url_up_to(bitmap, LARGEST)
}

/// Like `data_url`, for images up to `largest` px per side.
pub fn data_url_up_to(bitmap: HBITMAP, largest: i32) -> Option<String> {
    // Small values and -1 are Windows sentinel constants (close button, owner-drawn, etc.), not
    // bitmaps.
    if (-1..=16).contains(&(bitmap.0 as isize)) {
        return None;
    }
    let (width, height, pixels) = read(bitmap, largest)?;
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&rgba(pixels)).ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(file)))
}

fn read(bitmap: HBITMAP, largest: i32) -> Option<(u32, u32, Vec<u8>)> {
    let mut size = BITMAP::default();
    let known = unsafe { GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut size).cast())) };
    let (width, height) = (size.bmWidth, size.bmHeight.abs());
    if known == 0 || !(1..=largest).contains(&width) || !(1..=largest).contains(&height) {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // top row first
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let lines = unsafe {
        let dc = GetDC(None);
        let lines = GetDIBits(dc, bitmap, 0, height as u32, Some(pixels.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        lines
    };
    (lines == height).then_some((width as u32, height as u32, pixels))
}

/// Windows stores premultiplied BGRA; PNG requires straight (unpremultiplied) RGBA.
fn rgba(mut pixels: Vec<u8>) -> Vec<u8> {
    // Legacy images without alpha have 0 alpha for every pixel.
    let opaque = pixels.chunks_exact(4).all(|p| p[3] == 0);
    for p in pixels.chunks_exact_mut(4) {
        p.swap(0, 2);
        match p[3] {
            _ if opaque => p[3] = 255,
            0 | 255 => {}
            a => p[..3].iter_mut().for_each(|c| *c = (u32::from(*c) * 255 / u32::from(a)).min(255) as u8),
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_reordered_and_unmultiplied() {
        assert_eq!(rgba(vec![10, 20, 30, 255, 0, 0, 64, 128]), [30, 20, 10, 255, 127, 0, 0, 128]);
        // Without an alpha channel, treat as fully opaque.
        assert_eq!(rgba(vec![10, 20, 30, 0]), [30, 20, 10, 255]);
    }

    #[test]
    fn values_that_are_not_bitmaps_have_no_icon() {
        for value in [-1isize, 0, 1, 11, 0x7FFF_0001] {
            assert_eq!(data_url(HBITMAP(value as *mut _)), None, "{value}");
        }
    }
}
