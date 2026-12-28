use std::fs;
use std::io::Write;

use sfe_core::archive::{compress, extract, list, split};
use zip::write::SimpleFileOptions;

#[test]
fn compresses_lists_and_extracts_without_overwriting() {
    let d = tempfile::tempdir().unwrap();
    let folder = d.path().join("Thư mục");
    fs::create_dir_all(folder.join("trống")).unwrap();
    fs::write(folder.join("báo cáo.txt"), "nội dung").unwrap();
    fs::write(d.path().join("a.txt"), "a").unwrap();
    let zip = d.path().join("gói.zip");
    compress(&[folder.clone(), d.path().join("a.txt")], &zip).unwrap();

    let top: Vec<(String, bool)> = list(&zip, "").unwrap().into_iter().map(|i| (i.name, i.folder)).collect();
    assert_eq!(top, [("Thư mục".to_string(), true), ("a.txt".to_string(), false)]);
    let inside = list(&zip, "Thư mục").unwrap();
    assert_eq!(inside.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["báo cáo.txt", "trống"]);
    assert_eq!(inside[0].size, "nội dung".len() as u64);
    assert!(inside[0].modified_ms > 0);
    assert!(list(&zip, "không có").is_err());
    assert_eq!(split(&zip.join("Thư mục")), Some((zip.clone(), "Thư mục".into())));
    assert_eq!(split(d.path()), None);

    // Giải nén tại chỗ: tên đã có thì đặt tên khác.
    let made = extract(&zip, "", &[], d.path()).unwrap();
    let names: Vec<String> = made.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["Thư mục (2)", "a (2).txt"]);
    assert_eq!(fs::read_to_string(made[0].join("báo cáo.txt")).unwrap(), "nội dung");
    assert!(made[0].join("trống").is_dir());

    let out = d.path().join("chon");
    fs::create_dir(&out).unwrap();
    let made = extract(&zip, "Thư mục", &["báo cáo.txt".into()], &out).unwrap();
    assert_eq!(made, [out.join("báo cáo.txt")]);
}

#[test]
fn names_that_climb_out_are_ignored() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("xau.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    for name in ["../thoat.txt", "C:/tuyet-doi.txt", "ok/../../thoat2.txt", "tot.txt"] {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(b"x").unwrap();
    }
    zip.finish().unwrap();
    let out = d.path().join("ra");
    fs::create_dir(&out).unwrap();
    let made = extract(&path, "", &[], &out).unwrap();
    assert_eq!(made, [out.join("tot.txt")]);
    assert!(!d.path().join("thoat.txt").exists() && !d.path().join("thoat2.txt").exists());
    assert_eq!(list(&path, "").unwrap().len(), 1);
}
