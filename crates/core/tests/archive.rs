use std::fs;
use std::io::Write;
use std::time::{Duration, UNIX_EPOCH};

use sfe_core::archive::{Job, add, compress, compress_with, extract, extract_other, extract_with, is_other_archive, list, remove, split};
use sfe_core::error::ErrorCode;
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

    // Extract in place: rename if the name already exists.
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
fn modified_times_survive_compressing_and_extracting() {
    // Even seconds: ZIP timestamps have 2-second granularity.
    let when = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("a.txt");
    fs::write(&file, "a").unwrap();
    fs::File::options().write(true).open(&file).unwrap().set_modified(when).unwrap();
    let zip = d.path().join("g.zip");
    compress(std::slice::from_ref(&file), &zip).unwrap();
    assert_eq!(list(&zip, "").unwrap()[0].modified_ms, 1_600_000_000_000);
    let made = extract(&zip, "", &[], d.path()).unwrap();
    assert_eq!(fs::metadata(&made[0]).unwrap().modified().unwrap(), when);
}

#[test]
fn a_downloaded_zip_marks_what_it_extracts() {
    let when = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
    let d = tempfile::tempdir().unwrap();
    let folder = d.path().join("goi");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("a.exe"), "a").unwrap();
    fs::File::options().write(true).open(folder.join("a.exe")).unwrap().set_modified(when).unwrap();
    let zip = d.path().join("g.zip");
    compress(&[folder], &zip).unwrap();
    let mark = |p: &std::path::Path| {
        let mut stream = p.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        std::path::PathBuf::from(stream)
    };

    let plain = d.path().join("thuong");
    fs::create_dir(&plain).unwrap();
    let made = extract(&zip, "", &[], &plain).unwrap();
    assert!(fs::read(mark(&made[0].join("a.exe"))).is_err());

    // Mark-of-the-Web tag attached by browsers to downloaded files.
    let downloaded = "[ZoneTransfer]\r\nZoneId=3\r\n";
    fs::write(mark(&zip), downloaded).unwrap();
    let marked = d.path().join("tai");
    fs::create_dir(&marked).unwrap();
    let file = extract(&zip, "", &[], &marked).unwrap()[0].join("a.exe");
    assert_eq!(fs::read_to_string(mark(&file)).unwrap(), downloaded);
    // Writing the tag must not clobber the original modified time.
    assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), when);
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

#[test]
fn encrypted_zips_need_the_right_password() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("kin.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    let options = SimpleFileOptions::default().with_aes_encryption(zip::AesMode::Aes256, "bi-mat");
    zip.start_file("a.txt", options).unwrap();
    zip.write_all(b"noi dung").unwrap();
    zip.finish().unwrap();
    let out = d.path().join("ra");
    fs::create_dir(&out).unwrap();
    for password in [None, Some("sai")] {
        let err = extract_with(&path, "", &[], &out, password, &Job::default()).unwrap_err();
        assert_eq!(err.code, ErrorCode::Password);
        assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
    }
    let made = extract_with(&path, "", &[], &out, Some("bi-mat"), &Job::default()).unwrap();
    assert_eq!(fs::read_to_string(&made[0]).unwrap(), "noi dung");
}

#[test]
fn a_job_counts_bytes_and_can_be_cancelled() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("a.bin");
    fs::write(&file, vec![7u8; 300_000]).unwrap();
    let zip = d.path().join("g.zip");
    let job = Job::default();
    compress_with(std::slice::from_ref(&file), &zip, &job).unwrap();
    assert_eq!((job.done(), job.total()), (300_000, 300_000));

    let cancelled = Job::default();
    cancelled.cancel();
    let other = d.path().join("h.zip");
    assert_eq!(compress_with(&[file], &other, &cancelled).unwrap_err().code, ErrorCode::Cancelled);
    assert!(!other.exists());
    let out = d.path().join("ra");
    fs::create_dir(&out).unwrap();
    assert_eq!(extract_with(&zip, "", &[], &out, None, &cancelled).unwrap_err().code, ErrorCode::Cancelled);
}

#[test]
fn tar_is_extracted_by_windows_and_keeps_the_download_mark() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "a").unwrap();
    let tar = d.path().join("g.tar");
    let windows = std::env::var("SystemRoot").unwrap();
    let made = std::process::Command::new(format!(r"{windows}\System32\tar.exe"))
        .args(["-cf"]).arg(&tar).arg("-C").arg(d.path()).arg("a.txt").status().unwrap();
    assert!(made.success() && is_other_archive(&tar));
    fs::write(format!("{}:Zone.Identifier", tar.display()), "[ZoneTransfer]").unwrap();
    let out = d.path().join("ra");
    fs::create_dir(&out).unwrap();
    extract_other(&tar, &out, None, &Job::default()).unwrap();
    assert_eq!(fs::read_to_string(out.join("a.txt")).unwrap(), "a");
    assert_eq!(fs::read_to_string(format!("{}:Zone.Identifier", out.join("a.txt").display())).unwrap(), "[ZoneTransfer]");
}

#[test]
fn files_are_added_into_an_existing_zip() {
    let d = tempfile::tempdir().unwrap();
    let folder = d.path().join("thu");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("a.txt"), "cu").unwrap();
    let zip = d.path().join("g.zip");
    compress(&[folder], &zip).unwrap();
    fs::write(format!("{}:Zone.Identifier", zip.display()), "[ZoneTransfer]").unwrap();
    let new = d.path().join("a.txt");
    fs::write(&new, "moi").unwrap();

    add(&zip, "thu", std::slice::from_ref(&new), &Job::default()).unwrap();
    let names: Vec<String> = list(&zip, "thu").unwrap().into_iter().map(|i| i.name).collect();
    assert_eq!(names, ["a (2).txt", "a.txt"]);
    assert_eq!(fs::read_to_string(format!("{}:Zone.Identifier", zip.display())).unwrap(), "[ZoneTransfer]");
    let out = d.path().join("ra");
    fs::create_dir(&out).unwrap();
    extract(&zip, "thu", &[], &out).unwrap();
    assert_eq!(fs::read_to_string(out.join("a.txt")).unwrap(), "cu");
    assert_eq!(fs::read_to_string(out.join("a (2).txt")).unwrap(), "moi");
    // Do not add a ZIP file into itself, and leave no temp file behind.
    assert!(add(&zip, "", std::slice::from_ref(&zip), &Job::default()).is_err());
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 4);
}

#[test]
fn removes_entries_and_keeps_the_rest() {
    let d = tempfile::tempdir().unwrap();
    let folder = d.path().join("dir");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("bỏ.txt"), "x").unwrap();
    fs::write(folder.join("giữ.txt"), "giữ").unwrap();
    fs::write(d.path().join("bỏ.txt"), "ở gốc").unwrap();
    let zip = d.path().join("g.zip");
    compress(&[folder, d.path().join("bỏ.txt")], &zip).unwrap();

    remove(&zip, "dir", &["bỏ.txt".into()]).unwrap();
    let names = |inner: &str| list(&zip, inner).unwrap().into_iter().map(|i| i.name).collect::<Vec<_>>();
    assert_eq!(names(""), ["bỏ.txt", "dir"]);
    assert_eq!(names("dir"), ["giữ.txt"]);
    remove(&zip, "", &["dir".into()]).unwrap();
    assert_eq!(names(""), ["bỏ.txt"]);
    assert!(!d.path().join("g.zip.sfe-tmp").exists());
}

/// Extract into a new folder, returning an error code on failure.
fn unpack(archive: &std::path::Path, password: Option<&str>) -> Result<String, ErrorCode> {
    let out = tempfile::tempdir().unwrap();
    extract_other(archive, out.path(), password, &Job::default()).map_err(|e| e.code)?;
    Ok(fs::read_to_string(out.path().join("a.txt")).unwrap())
}

#[test]
fn seven_zip_with_a_password() {
    use sevenz_rust2::encoder_options::{AesEncoderOptions, Lzma2Options};
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, Password};
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("g.7z");
    let mut writer = ArchiveWriter::create(&path).unwrap();
    writer.set_content_methods(vec![AesEncoderOptions::new(Password::from("bí mật")).into(), Lzma2Options::from_level(1).into()]);
    writer.push_archive_entry(ArchiveEntry::new_file("a.txt"), Some("chào".as_bytes())).unwrap();
    writer.finish().unwrap();

    assert_eq!(unpack(&path, None), Err(ErrorCode::Password));
    assert_eq!(unpack(&path, Some("sai")), Err(ErrorCode::Password));
    assert_eq!(unpack(&path, Some("bí mật")).as_deref(), Ok("chào"));
}

#[test]
fn rar_with_a_password() {
    // Only runs on machines with WinRAR installed: the app cannot create RAR files itself.
    let rar = std::path::Path::new(r"C:\Program Files\WinRAR\Rar.exe");
    if !rar.is_file() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "hello").unwrap();
    for (name, switch) in [("data.rar", "-pbi-mat"), ("names.rar", "-hpbi-mat")] {
        let made = std::process::Command::new(rar).current_dir(d.path()).args(["a", "-idq", switch, name, "a.txt"]).status().unwrap();
        assert!(made.success());
        let path = d.path().join(name);
        assert_eq!(unpack(&path, None), Err(ErrorCode::Password), "{name}");
        assert_eq!(unpack(&path, Some("sai")), Err(ErrorCode::Password), "{name}");
        assert_eq!(unpack(&path, Some("bi-mat")).as_deref(), Ok("hello"), "{name}");
    }
}
