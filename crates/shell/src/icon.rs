//! Icon của một mục trong menu Windows, đổi sang ảnh PNG để giao diện vẽ.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, GetDIBits, GetObjectW, HBITMAP, ReleaseDC,
};

/// Icon menu cỡ 16-64 px; lớn hơn nữa thì không phải icon.
const LARGEST: i32 = 128;

/// `None` nếu không có icon hoặc không đọc được: lệnh vẫn dùng được khi thiếu icon.
pub fn data_url(bitmap: HBITMAP) -> Option<String> {
    data_url_up_to(bitmap, LARGEST)
}

/// Như `data_url`, cho ảnh tới `largest` px mỗi chiều.
pub fn data_url_up_to(bitmap: HBITMAP, largest: i32) -> Option<String> {
    // Các giá trị nhỏ và -1 là hằng số của Windows (nút đóng, tự vẽ...), không phải ảnh.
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
            biHeight: -height, // hàng trên cùng trước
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

/// Windows để màu theo thứ tự BGRA và đã nhân sẵn với độ trong; PNG cần RGBA chưa nhân.
fn rgba(mut pixels: Vec<u8>) -> Vec<u8> {
    // Ảnh kiểu cũ không có độ trong: mọi điểm ghi 0.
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
        // Không có độ trong thì coi như đặc.
        assert_eq!(rgba(vec![10, 20, 30, 0]), [30, 20, 10, 255]);
    }

    #[test]
    fn values_that_are_not_bitmaps_have_no_icon() {
        for value in [-1isize, 0, 1, 11, 0x7FFF_0001] {
            assert_eq!(data_url(HBITMAP(value as *mut _)), None, "{value}");
        }
    }
}
