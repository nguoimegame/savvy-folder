use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::ErrorKind;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::json;
use sfe_core::cleanup::{Action, Suggestion, suggest};
use tempfile::tempdir;

const ATTR_HIDDEN: u32 = 0x2;
const ATTR_SYSTEM: u32 = 0x4;
const NGAY_GIAY: u64 = 86_400;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetFileAttributesW(path: *const u16, attrs: u32) -> i32;
}

/// Use whole-second timestamps to avoid millisecond drift at the 30- and 90-day boundaries.
fn moc_hien_tai() -> (SystemTime, i64) {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    (UNIX_EPOCH + Duration::from_secs(secs), (secs as i64) * 1000)
}

fn dat_tuoi(path: &Path, now: SystemTime, tuoi: Duration) {
    let file = OpenOptions::new().write(true).open(path).unwrap();
    file.set_times(FileTimes::new().set_modified(now - tuoi)).unwrap();
}

fn ghi_file_cu(path: &Path, noi_dung: &[u8], now: SystemTime, tuoi: Duration) {
    fs::write(path, noi_dung).unwrap();
    dat_tuoi(path, now, tuoi);
}

fn dat_thuoc_tinh(path: &Path, attrs: u32) {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    assert_ne!(unsafe { SetFileAttributesW(wide.as_ptr(), attrs) }, 0);
}

fn ten_cac_de_xuat(list: &[Suggestion]) -> Vec<String> {
    list.iter()
        .map(|s| s.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn xoa_ban_sao_trung_noi_dung() {
    let d = tempdir().unwrap();
    let (_, now_ms) = moc_hien_tai();

    // Exact duplicates of the original file.
    fs::write(d.path().join("bao cao.pdf"), b"noi dung giong nhau").unwrap();
    fs::write(d.path().join("bao cao (1).pdf"), b"noi dung giong nhau").unwrap();
    fs::write(d.path().join("bao cao (23).pdf"), b"noi dung giong nhau").unwrap();
    fs::write(d.path().join("anh.png"), b"du lieu anh").unwrap();
    fs::write(d.path().join("anh - Copy.png"), b"du lieu anh").unwrap();
    fs::write(d.path().join("anh - Copy (2).png"), b"du lieu anh").unwrap();
    fs::write(d.path().join("khong_duoi"), b"abc").unwrap();
    fs::write(d.path().join("khong_duoi (1)"), b"abc").unwrap();

    // Must not be suggested for deletion: different content, different size, or no original file.
    fs::write(d.path().join("khac.txt"), b"12345").unwrap();
    fs::write(d.path().join("khac (1).txt"), b"12346").unwrap();
    fs::write(d.path().join("khac_co.txt"), b"123").unwrap();
    fs::write(d.path().join("khac_co (1).txt"), b"1234").unwrap();
    fs::write(d.path().join("mo_coi (1).txt"), b"chi co mot file").unwrap();

    let list = suggest(d.path(), now_ms).unwrap();
    assert_eq!(
        ten_cac_de_xuat(&list),
        [
            "anh - Copy (2).png",
            "anh - Copy.png",
            "bao cao (1).pdf",
            "bao cao (23).pdf",
            "khong_duoi (1)",
        ]
    );
    assert!(list.iter().all(|s| s.action == Action::Delete));
    let bao_cao = list.iter().find(|s| s.path == d.path().join("bao cao (1).pdf")).unwrap();
    assert_eq!(bao_cao.size, b"noi dung giong nhau".len() as u64);
}

#[test]
fn so_sanh_file_lon_theo_tung_khoi() {
    let d = tempdir().unwrap();
    let (_, now_ms) = moc_hien_tai();
    let lon = vec![0x5Au8; 200 * 1024];
    let mut lech = lon.clone();
    *lech.last_mut().unwrap() = 0x5B;

    fs::write(d.path().join("lon.bin"), &lon).unwrap();
    fs::write(d.path().join("lon (1).bin"), &lon).unwrap();
    fs::write(d.path().join("lech.bin"), &lon).unwrap();
    fs::write(d.path().join("lech (1).bin"), &lech).unwrap();

    let list = suggest(d.path(), now_ms).unwrap();
    assert_eq!(ten_cac_de_xuat(&list), ["lon (1).bin"]);
    assert_eq!(list[0].action, Action::Delete);
    assert_eq!(list[0].size, lon.len() as u64);
}

#[test]
fn xoa_bo_cai_cu_hon_30_ngay() {
    let d = tempdir().unwrap();
    let (now, now_ms) = moc_hien_tai();

    ghi_file_cu(&d.path().join("a_setup.exe"), b"exe", now, Duration::from_secs(31 * NGAY_GIAY));
    ghi_file_cu(&d.path().join("b.MSI"), b"msi", now, Duration::from_secs(40 * NGAY_GIAY));
    ghi_file_cu(&d.path().join("c.Msix"), b"msix", now, Duration::from_secs(30 * NGAY_GIAY + 1));
    // Keep if exactly 30 days old or newer.
    ghi_file_cu(&d.path().join("vua_du_setup.exe"), b"30d", now, Duration::from_secs(30 * NGAY_GIAY));
    ghi_file_cu(&d.path().join("moi.msi"), b"new", now, Duration::from_secs(5 * NGAY_GIAY));
    // A non-empty folder ending in .exe is not an installer.
    fs::create_dir(d.path().join("thu_muc.exe")).unwrap();
    fs::write(d.path().join("thu_muc.exe").join("x"), b"1").unwrap();

    let list = suggest(d.path(), now_ms).unwrap();
    assert_eq!(ten_cac_de_xuat(&list), ["a_setup.exe", "b.MSI", "c.Msix"]);
    assert!(list.iter().all(|s| s.action == Action::Delete));
}

#[test]
fn xoa_thu_muc_rong_va_giu_thu_muc_co_noi_dung() {
    let d = tempdir().unwrap();
    let (_, now_ms) = moc_hien_tai();

    fs::create_dir(d.path().join("trong")).unwrap();
    fs::create_dir(d.path().join("co_file")).unwrap();
    fs::write(d.path().join("co_file").join("a.txt"), b"x").unwrap();

    // A folder containing only hidden files is not considered empty.
    fs::create_dir(d.path().join("chi_co_file_an")).unwrap();
    let mut o = OpenOptions::new();
    o.write(true).create(true).attributes(ATTR_HIDDEN);
    o.open(d.path().join("chi_co_file_an").join("desktop.ini")).unwrap();

    let list = suggest(d.path(), now_ms).unwrap();
    assert_eq!(ten_cac_de_xuat(&list), ["trong"]);
    assert_eq!(list[0].path, d.path().join("trong"));
    assert_eq!(list[0].action, Action::Delete);
    assert_eq!(list[0].size, 0);
}

#[test]
fn chuyen_file_le_cu_hon_90_ngay_theo_duoi() {
    let d = tempdir().unwrap();
    let (now, now_ms) = moc_hien_tai();
    let cu = Duration::from_secs(91 * NGAY_GIAY);
    let vua_qua = Duration::from_secs(90 * NGAY_GIAY + 1);

    let mau = [
        ("a_hinh.JPG", "Ảnh"),
        ("b_heic.heic", "Ảnh"),
        ("c_phim.mp4", "Video"),
        ("d_mkv.MKV", "Video"),
        ("e_nhac.mp3", "Nhạc"),
        ("f_flac.flac", "Nhạc"),
        ("g_tai_lieu.pdf", "Tài liệu"),
        ("h_bang.CSV", "Tài liệu"),
        ("i_nen.zip", "File nén"),
        ("j_iso.iso", "File nén"),
    ];
    for (ten, _) in mau {
        ghi_file_cu(&d.path().join(ten), b"du lieu", now, cu);
    }
    ghi_file_cu(&d.path().join("k_vua_qua.md"), b"md", now, vua_qua);

    // Skip if exactly 90 days old, newer, or not a listed extension.
    ghi_file_cu(&d.path().join("vua_du_90.jpg"), b"x", now, Duration::from_secs(90 * NGAY_GIAY));
    ghi_file_cu(&d.path().join("moi.pdf"), b"x", now, Duration::from_secs(10 * NGAY_GIAY));
    ghi_file_cu(&d.path().join("nhat_ky.log"), b"x", now, Duration::from_secs(120 * NGAY_GIAY));

    let list = suggest(d.path(), now_ms).unwrap();
    let ket_qua: Vec<(String, Action)> = list
        .into_iter()
        .map(|s| (s.path.file_name().unwrap().to_string_lossy().into_owned(), s.action))
        .collect();
    let mut mong_doi: Vec<(String, Action)> = mau
        .into_iter()
        .map(|(ten, thu_muc)| (ten.into(), Action::MoveTo(thu_muc.into())))
        .collect();
    mong_doi.push(("k_vua_qua.md".into(), Action::MoveTo("Tài liệu".into())));
    assert_eq!(ket_qua, mong_doi);
}

#[test]
fn khong_chuyen_khi_dich_da_ton_tai() {
    let d = tempdir().unwrap();
    let (now, now_ms) = moc_hien_tai();
    let cu = Duration::from_secs(100 * NGAY_GIAY);

    fs::create_dir(d.path().join("Ảnh")).unwrap();
    fs::write(d.path().join("Ảnh").join("trung.jpg"), b"co san").unwrap();
    ghi_file_cu(&d.path().join("trung.jpg"), b"moi", now, cu);
    ghi_file_cu(&d.path().join("rieng.jpg"), b"rieng", now, cu);

    // Do not suggest moving if a regular file occupies the destination folder path.
    fs::write(d.path().join("Video"), b"la file").unwrap();
    ghi_file_cu(&d.path().join("phim.mp4"), b"mp4", now, cu);

    let list = suggest(d.path(), now_ms).unwrap();
    assert_eq!(ten_cac_de_xuat(&list), ["rieng.jpg"]);
    assert_eq!(list[0].action, Action::MoveTo("Ảnh".into()));
}

#[test]
fn uu_tien_luat_dau_tien_va_moi_muc_toi_da_mot_de_xuat() {
    let d = tempdir().unwrap();
    let (now, now_ms) = moc_hien_tai();
    let cu_100 = Duration::from_secs(100 * NGAY_GIAY);
    let cu_40 = Duration::from_secs(40 * NGAY_GIAY);

    // Matches both rule 1 (duplicate) and rule 4 (image > 90 days): prefer rule 1 (delete).
    ghi_file_cu(&d.path().join("anh.jpg"), b"giong", now, cu_100);
    ghi_file_cu(&d.path().join("anh (1).jpg"), b"giong", now, cu_100);

    // Matches both rule 1 (duplicate) and rule 2 (installer > 30 days): at most 1 suggestion per item.
    ghi_file_cu(&d.path().join("setup.exe"), b"bo cai", now, cu_40);
    ghi_file_cu(&d.path().join("setup (1).exe"), b"bo cai", now, cu_40);

    let list = suggest(d.path(), now_ms).unwrap();
    assert_eq!(ten_cac_de_xuat(&list), ["anh (1).jpg", "setup (1).exe", "setup.exe", "anh.jpg"]);
    assert_eq!(list[0].action, Action::Delete);
    assert_eq!(list[1].action, Action::Delete);
    assert!(list[1].reason.contains("Bản sao"), "{}", list[1].reason);
    assert_eq!(list[2].action, Action::Delete);
    assert!(list[2].reason.contains("30 ngày"), "{}", list[2].reason);
    assert_eq!(list[3].action, Action::MoveTo("Ảnh".into()));
}

#[test]
fn bo_qua_file_an_he_thong_lien_ket_va_muc_con_sau() {
    let d = tempdir().unwrap();
    let ngoai_rong = tempdir().unwrap();
    let ngoai_anh = tempdir().unwrap();
    let (now, now_ms) = moc_hien_tai();
    let cu = Duration::from_secs(100 * NGAY_GIAY);

    // Old hidden and system files.
    for (ten, attr) in [("an_setup.exe", ATTR_HIDDEN), ("he_thong_setup.exe", ATTR_SYSTEM)] {
        let mut o = OpenOptions::new();
        o.write(true).create(true).attributes(attr);
        let file: File = o.open(d.path().join(ten)).unwrap();
        file.set_times(FileTimes::new().set_modified(now - cu)).unwrap();
    }

    // Empty hidden folder.
    let thu_muc_an = d.path().join("thu_muc_an");
    fs::create_dir(&thu_muc_an).unwrap();
    dat_thuoc_tinh(&thu_muc_an, ATTR_HIDDEN);

    // Junction pointing to an external empty folder: do not follow and do not suggest deleting.
    let lien_ket_rong = d.path().join("lien_ket_rong");
    let ok = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&lien_ket_rong)
        .arg(ngoai_rong.path())
        .output()
        .unwrap();
    assert!(ok.status.success());

    // Junction matching destination folder name "Ảnh": do not follow when checking file moves.
    let lien_ket_anh = d.path().join("Ảnh");
    let ok = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&lien_ket_anh)
        .arg(ngoai_anh.path())
        .output()
        .unwrap();
    assert!(ok.status.success());
    ghi_file_cu(&d.path().join("hinh_cu.jpg"), b"jpg", now, cu);

    // Only inspect direct children; do not recurse into subfolders.
    fs::create_dir_all(d.path().join("con").join("rong_ben_trong")).unwrap();
    ghi_file_cu(&d.path().join("con").join("bo_cai_setup.exe"), b"exe", now, cu);
    fs::write(d.path().join("con").join("a.txt"), b"x").unwrap();
    fs::write(d.path().join("con").join("a (1).txt"), b"x").unwrap();

    let list = suggest(d.path(), now_ms).unwrap();
    // Remove junctions before cleaning up the temp folder.
    fs::remove_dir(&lien_ket_rong).unwrap();
    fs::remove_dir(&lien_ket_anh).unwrap();
    assert!(list.is_empty(), "không được đề xuất mục nào, nhưng nhận được: {list:?}");
}

#[test]
fn sap_xep_xoa_truoc_chuyen_sau_roi_theo_ten() {
    let d = tempdir().unwrap();
    let (now, now_ms) = moc_hien_tai();
    let cu = Duration::from_secs(100 * NGAY_GIAY);

    fs::create_dir(d.path().join("z_rong")).unwrap();
    ghi_file_cu(&d.path().join("b_setup.exe"), b"exe", now, cu);
    fs::write(d.path().join("a.txt"), b"giong").unwrap();
    fs::write(d.path().join("a (1).txt"), b"giong").unwrap();

    ghi_file_cu(&d.path().join("z_anh.jpg"), b"jpg", now, cu);
    ghi_file_cu(&d.path().join("a_tai_lieu.pdf"), b"pdf", now, cu);
    ghi_file_cu(&d.path().join("m_nhac.mp3"), b"mp3", now, cu);

    let list = suggest(d.path(), now_ms).unwrap();
    assert_eq!(
        ten_cac_de_xuat(&list),
        ["a (1).txt", "b_setup.exe", "z_rong", "a_tai_lieu.pdf", "m_nhac.mp3", "z_anh.jpg"]
    );
    assert!(list[..3].iter().all(|s| s.action == Action::Delete));
    assert!(list[3..].iter().all(|s| matches!(s.action, Action::MoveTo(_))));
}

#[test]
fn tuan_tu_hoa_json_dung_dinh_dang() {
    let xoa = Suggestion {
        path: r"C:\Temp\old.exe".into(),
        action: Action::Delete,
        reason: "Bộ cài đã cũ hơn 30 ngày".into(),
        size: 128,
    };
    let chuyen = Suggestion {
        path: r"C:\Temp\pic.jpg".into(),
        action: Action::MoveTo("Ảnh".into()),
        reason: "File đã cũ hơn 90 ngày, nên gom vào thư mục \"Ảnh\"".into(),
        size: 256,
    };

    assert_eq!(
        serde_json::to_value(&xoa).unwrap(),
        json!({
            "path": r"C:\Temp\old.exe",
            "action": { "kind": "delete" },
            "reason": "Bộ cài đã cũ hơn 30 ngày",
            "size": 128
        })
    );
    assert_eq!(
        serde_json::to_value(&chuyen).unwrap(),
        json!({
            "path": r"C:\Temp\pic.jpg",
            "action": { "kind": "moveTo", "folder": "Ảnh" },
            "reason": "File đã cũ hơn 90 ngày, nên gom vào thư mục \"Ảnh\"",
            "size": 256
        })
    );
}

#[test]
fn thu_muc_khong_ton_tai_tra_ve_loi() {
    let d = tempdir().unwrap();
    let (_, now_ms) = moc_hien_tai();
    let err = suggest(&d.path().join("khong_ton_tai"), now_ms).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
}

#[test]
fn chuong_trinh_chay_thang_khong_phai_bo_cai() {
    let d = tempdir().unwrap();
    let (now, now_ms) = moc_hien_tai();
    for ten in ["rufus-4.5.exe", "chrome.exe", "uninstall.exe", "unins000.exe", "npp.8.6.Installer.exe", "ZoomSETUP.EXE"] {
        ghi_file_cu(&d.path().join(ten), ten.as_bytes(), now, Duration::from_secs(60 * NGAY_GIAY));
    }
    let list = suggest(d.path(), now_ms).unwrap();
    assert_eq!(ten_cac_de_xuat(&list), ["npp.8.6.Installer.exe", "ZoomSETUP.EXE"]);
}
