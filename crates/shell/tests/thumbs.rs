use std::path::PathBuf;

use sfe_shell::ThumbHost;

fn host() -> ThumbHost {
    ThumbHost::new(PathBuf::from(env!("CARGO_BIN_EXE_sfe-shell-host")))
}

#[test]
fn draws_icons_and_picture_thumbnails() {
    let d = tempfile::tempdir().unwrap();
    let text = d.path().join("ghi.txt");
    std::fs::write(&text, "x").unwrap();
    let picture = d.path().join("anh.png");
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, 64, 64);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header().unwrap().write_image_data(&[200u8; 64 * 64 * 3]).unwrap();
    std::fs::write(&picture, file).unwrap();

    let host = host();
    for (path, icon_only) in [(&text, true), (&picture, false)] {
        let png = host.image(path, 64, icon_only).unwrap();
        assert!(png.starts_with("data:image/png;base64,"), "{png}");
    }
    assert_eq!(host.image(&d.path().join("vang"), 64, false), None);
    // One failing item does not break the renderer process.
    assert!(host.image(&text, 32, true).is_some());
}

#[test]
fn reads_picture_dimensions() {
    let d = tempfile::tempdir().unwrap();
    let picture = d.path().join("anh.png");
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, 64, 32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header().unwrap().write_image_data(&[200u8; 64 * 32 * 3]).unwrap();
    std::fs::write(&picture, file).unwrap();
    let details = host().details(&picture).unwrap();
    assert_eq!(details.dimensions, "64 x 32");
    assert_eq!(details.author, "");
}
