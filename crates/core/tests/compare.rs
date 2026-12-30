use std::fs::{self, FileTimes, OpenOptions};
use std::io::ErrorKind;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::json;
use sfe_core::compare::{Compared, Options, Status};
use tempfile::tempdir;

/// `Diff` without the times, which these tests check through the status.
#[derive(Debug, PartialEq)]
struct Diff {
    rel: String,
    status: Status,
    is_folder: bool,
    left_size: Option<u64>,
    right_size: Option<u64>,
}

#[derive(Debug)]
struct KetQua {
    diffs: Vec<Diff>,
    complete: bool,
}

fn compare(left: &Path, right: &Path, stop: &AtomicBool) -> std::io::Result<KetQua> {
    compare_as(left, right, Options::default(), stop)
}

fn compare_as(left: &Path, right: &Path, options: Options, stop: &AtomicBool) -> std::io::Result<KetQua> {
    let Compared { diffs, complete } = sfe_core::compare::compare(left, right, options, stop)?;
    let diffs = diffs.into_iter().map(|d| Diff { rel: d.rel, status: d.status, is_folder: d.is_folder, left_size: d.left_size, right_size: d.right_size }).collect();
    Ok(KetQua { diffs, complete })
}

const ATTR_HIDDEN: u32 = 0x2;
const ATTR_SYSTEM: u32 = 0x4;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetFileAttributesW(path: *const u16, attrs: u32) -> i32;
}

/// Whole-second timestamp in the past for deterministic 2-second boundary checks.
fn moc_thoi_gian() -> SystemTime {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    UNIX_EPOCH + Duration::from_secs(secs.saturating_sub(3600))
}

fn dat_thoi_gian(path: &Path, mtime: SystemTime) {
    let file = OpenOptions::new().write(true).open(path).unwrap();
    file.set_times(FileTimes::new().set_modified(mtime)).unwrap();
}

fn ghi_file(path: &Path, noi_dung: &[u8], mtime: SystemTime) {
    if let Some(cha) = path.parent() {
        fs::create_dir_all(cha).unwrap();
    }
    fs::write(path, noi_dung).unwrap();
    dat_thoi_gian(path, mtime);
}

fn dat_thuoc_tinh(path: &Path, attrs: u32) {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    assert_ne!(unsafe { SetFileAttributesW(wide.as_ptr(), attrs) }, 0);
}

/// Ensure the deny ACL is removed before `TempDir` cleans up the temp folder.
struct MoKhoa<'a>(&'a Path);

impl Drop for MoKhoa<'_> {
    fn drop(&mut self) {
        let _ = Command::new("icacls").arg(self.0).args(["/remove:d", "*S-1-1-0"]).output();
    }
}

#[test]
fn hai_thu_muc_giong_nhau_khong_co_khac_biet() {
    let trai = tempdir().unwrap();
    let phai = tempdir().unwrap();
    let stop = AtomicBool::new(false);

    // Two empty folders.
    let rong = compare(trai.path(), phai.path(), &stop).unwrap();
    assert!(rong.complete);
    assert!(rong.diffs.is_empty());

    // Same size and modified time within 2 seconds.
    let moc = moc_thoi_gian();
    ghi_file(&trai.path().join("giong.txt"), b"hello", moc);
    ghi_file(&phai.path().join("giong.txt"), b"hello", moc + Duration::from_secs(1));
    ghi_file(&trai.path().join("con").join("bien.bin"), b"1234", moc);
    ghi_file(&phai.path().join("con").join("bien.bin"), b"1234", moc + Duration::from_secs(2));

    let ket_qua = compare(trai.path(), phai.path(), &stop).unwrap();
    assert!(ket_qua.complete);
    assert!(ket_qua.diffs.is_empty(), "không được có khác biệt: {:?}", ket_qua.diffs);
}

#[test]
fn chi_co_ben_trai_va_chi_co_ben_phai_khong_di_vao_thu_muc_mot_ben() {
    let trai = tempdir().unwrap();
    let phai = tempdir().unwrap();
    let moc = moc_thoi_gian();
    let stop = AtomicBool::new(false);

    ghi_file(&trai.path().join("a_trai.txt"), b"12345", moc);
    ghi_file(&phai.path().join("b_phai.txt"), b"123", moc);

    // One-sided folder with nested files: report a single entry and do not recurse into it.
    ghi_file(&trai.path().join("c_thu_muc_trai").join("sau").join("an_tu.txt"), b"x", moc);
    ghi_file(&phai.path().join("d_thu_muc_phai").join("con.txt"), b"y", moc);

    let ket_qua = compare(trai.path(), phai.path(), &stop).unwrap();
    assert!(ket_qua.complete);
    assert_eq!(
        ket_qua.diffs,
        vec![
            Diff {
                rel: "a_trai.txt".into(),
                status: Status::OnlyLeft,
                is_folder: false,
                left_size: Some(5),
                right_size: None,
            },
            Diff {
                rel: "b_phai.txt".into(),
                status: Status::OnlyRight,
                is_folder: false,
                left_size: None,
                right_size: Some(3),
            },
            Diff {
                rel: "c_thu_muc_trai".into(),
                status: Status::OnlyLeft,
                is_folder: true,
                left_size: None,
                right_size: None,
            },
            Diff {
                rel: "d_thu_muc_phai".into(),
                status: Status::OnlyRight,
                is_folder: true,
                left_size: None,
                right_size: None,
            },
        ]
    );
}

#[test]
fn phan_loai_moi_hon_va_khac_nhau_theo_gio_sua_va_dung_luong() {
    let trai = tempdir().unwrap();
    let phai = tempdir().unwrap();
    let moc = moc_thoi_gian();
    let stop = AtomicBool::new(false);

    // Same time (within 2 seconds) but different size -> Different.
    ghi_file(&trai.path().join("a_khac_co.txt"), b"123", moc);
    ghi_file(&phai.path().join("a_khac_co.txt"), b"123456", moc + Duration::from_secs(2));

    // Left is newer by more than 2 seconds (even with the same size) -> NewerLeft.
    ghi_file(&trai.path().join("b_trai_moi.txt"), b"aaaa", moc + Duration::from_secs(5));
    ghi_file(&phai.path().join("b_trai_moi.txt"), b"bbbb", moc);

    // Right is newer by more than 2 seconds (and different size) -> NewerRight.
    ghi_file(&trai.path().join("c_phai_moi.txt"), b"cu", moc);
    ghi_file(&phai.path().join("c_phai_moi.txt"), b"moi_hon", moc + Duration::from_secs(10));

    let ket_qua = compare(trai.path(), phai.path(), &stop).unwrap();
    assert!(ket_qua.complete);
    assert_eq!(
        ket_qua.diffs,
        vec![
            Diff {
                rel: "a_khac_co.txt".into(),
                status: Status::Different,
                is_folder: false,
                left_size: Some(3),
                right_size: Some(6),
            },
            Diff {
                rel: "b_trai_moi.txt".into(),
                status: Status::NewerLeft,
                is_folder: false,
                left_size: Some(4),
                right_size: Some(4),
            },
            Diff {
                rel: "c_phai_moi.txt".into(),
                status: Status::NewerRight,
                is_folder: false,
                left_size: Some(2),
                right_size: Some(7),
            },
        ]
    );
}

#[test]
fn khop_ten_khong_phan_biet_hoa_thuong_va_de_quy_dung_dau_gach_cheo_nguoc() {
    let trai = tempdir().unwrap();
    let phai = tempdir().unwrap();
    let moc = moc_thoi_gian();
    let stop = AtomicBool::new(false);

    // Different casing with the same size and modified time -> identical.
    ghi_file(&trai.path().join("TaiLieu").join("Con").join("Giong.TXT"), b"ok", moc);
    ghi_file(&phai.path().join("tailieu").join("con").join("giong.txt"), b"ok", moc);

    // Different casing and right is newer.
    ghi_file(&trai.path().join("TaiLieu").join("Con").join("BaoCao.DOC"), b"cu", moc);
    ghi_file(
        &phai.path().join("tailieu").join("con").join("baocao.doc"),
        b"moi",
        moc + Duration::from_secs(60),
    );

    // Unique files inside a shared subfolder.
    ghi_file(&trai.path().join("TaiLieu").join("Con").join("RiengTrai.txt"), b"1", moc);
    ghi_file(&phai.path().join("tailieu").join("con").join("rieng_phai.txt"), b"12", moc);

    let ket_qua = compare(trai.path(), phai.path(), &stop).unwrap();
    assert!(ket_qua.complete);
    assert!(ket_qua.diffs.iter().all(|d| !d.rel.contains('/')));
    assert_eq!(
        ket_qua.diffs,
        vec![
            Diff {
                rel: r"TaiLieu\Con\BaoCao.DOC".into(),
                status: Status::NewerRight,
                is_folder: false,
                left_size: Some(2),
                right_size: Some(3),
            },
            Diff {
                rel: r"TaiLieu\Con\rieng_phai.txt".into(),
                status: Status::OnlyRight,
                is_folder: false,
                left_size: None,
                right_size: Some(2),
            },
            Diff {
                rel: r"TaiLieu\Con\RiengTrai.txt".into(),
                status: Status::OnlyLeft,
                is_folder: false,
                left_size: Some(1),
                right_size: None,
            },
        ]
    );
}

#[test]
fn mot_ben_la_file_mot_ben_la_thu_muc_bao_khac_nhau() {
    let trai = tempdir().unwrap();
    let phai = tempdir().unwrap();
    let moc = moc_thoi_gian();
    let stop = AtomicBool::new(false);

    // Left is a folder (with files inside), right is a file.
    ghi_file(&trai.path().join("a_xung_dot").join("ben_trong.txt"), b"noi dung", moc);
    ghi_file(&phai.path().join("A_XUNG_DOT"), b"12345", moc);

    // Left is a file, right is a folder (with files inside).
    ghi_file(&trai.path().join("b_nguoc_lai"), b"123456789", moc);
    ghi_file(&phai.path().join("B_Nguoc_Lai").join("con.txt"), b"x", moc);

    let ket_qua = compare(trai.path(), phai.path(), &stop).unwrap();
    assert!(ket_qua.complete);
    assert_eq!(
        ket_qua.diffs,
        vec![
            Diff {
                rel: "a_xung_dot".into(),
                status: Status::Different,
                is_folder: false,
                left_size: None,
                right_size: Some(5),
            },
            Diff {
                rel: "b_nguoc_lai".into(),
                status: Status::Different,
                is_folder: false,
                left_size: Some(9),
                right_size: None,
            },
        ]
    );
}

#[test]
fn bo_qua_muc_an_he_thong_va_lien_ket() {
    let trai = tempdir().unwrap();
    let phai = tempdir().unwrap();
    let ngoai = tempdir().unwrap();
    let moc = moc_thoi_gian();
    let stop = AtomicBool::new(false);

    ghi_file(&ngoai.path().join("ngoai.txt"), b"du lieu", moc);

    // Hidden and system files on one side must be ignored.
    for (ten, attr) in [("an.txt", ATTR_HIDDEN), ("he_thong.sys", ATTR_SYSTEM)] {
        let mut o = OpenOptions::new();
        o.write(true).create(true).attributes(attr);
        o.open(trai.path().join(ten)).unwrap();
    }

    // Hidden folder on the right must be ignored.
    let thu_muc_an = phai.path().join("thu_muc_an");
    fs::create_dir(&thu_muc_an).unwrap();
    dat_thuoc_tinh(&thu_muc_an, ATTR_HIDDEN);

    // Both external junctions and junctions looping back to the root are ignored.
    let lien_ket_ngoai = trai.path().join("lien_ket_ngoai");
    let ok = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&lien_ket_ngoai)
        .arg(ngoai.path())
        .output()
        .unwrap();
    assert!(ok.status.success());

    let lien_ket_vong = phai.path().join("vong");
    let ok = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&lien_ket_vong)
        .arg(phai.path())
        .output()
        .unwrap();
    assert!(ok.status.success());

    let ket_qua = compare(trai.path(), phai.path(), &stop).unwrap();
    fs::remove_dir(&lien_ket_ngoai).unwrap();
    fs::remove_dir(&lien_ket_vong).unwrap();

    assert!(ket_qua.complete);
    assert!(ket_qua.diffs.is_empty(), "không được báo mục bị bỏ qua: {:?}", ket_qua.diffs);
}

#[test]
fn sap_xep_theo_rel_khong_phan_biet_hoa_thuong() {
    let trai = tempdir().unwrap();
    let phai = tempdir().unwrap();
    let moc = moc_thoi_gian();
    let stop = AtomicBool::new(false);

    ghi_file(&trai.path().join("z.txt"), b"1", moc);
    ghi_file(&phai.path().join("A.txt"), b"1", moc);
    ghi_file(&trai.path().join("m.txt"), b"1", moc);
    ghi_file(&trai.path().join("b").join("C.txt"), b"1", moc);
    ghi_file(&phai.path().join("B").join("a.txt"), b"1", moc);

    let ket_qua = compare(trai.path(), phai.path(), &stop).unwrap();
    assert!(ket_qua.complete);
    let rels: Vec<&str> = ket_qua.diffs.iter().map(|d| d.rel.as_str()).collect();
    assert_eq!(rels, vec!["A.txt", r"b\a.txt", r"b\C.txt", "m.txt", "z.txt"]);
}

#[test]
fn dung_som_khi_stop_duoc_bat() {
    let trai = tempdir().unwrap();
    let phai = tempdir().unwrap();
    let moc = moc_thoi_gian();
    ghi_file(&trai.path().join("a.txt"), b"1", moc);

    let stop = AtomicBool::new(true);
    let ket_qua = compare(trai.path(), phai.path(), &stop).unwrap();
    assert!(!ket_qua.complete);
}

#[test]
fn loi_khi_goc_khong_doc_duoc_va_bao_thu_muc_con_khong_doc_duoc() {
    let trai = tempdir().unwrap();
    let phai = tempdir().unwrap();
    let moc = moc_thoi_gian();
    let stop = AtomicBool::new(false);

    // Nonexistent root folder -> error.
    let err_trai = compare(&trai.path().join("khong_co"), phai.path(), &stop).unwrap_err();
    assert_eq!(err_trai.kind(), ErrorKind::NotFound);
    let err_phai = compare(trai.path(), &phai.path().join("khong_co"), &stop).unwrap_err();
    assert_eq!(err_phai.kind(), ErrorKind::NotFound);

    // Root path is a regular file -> error.
    let file_goc = trai.path().join("la_file.txt");
    ghi_file(&file_goc, b"x", moc);
    assert!(compare(&file_goc, phai.path(), &stop).is_err());

    // Unreadable subfolder is reported as such while the rest is compared normally.
    let trai_goc = tempdir().unwrap();
    let phai_goc = tempdir().unwrap();
    ghi_file(&trai_goc.path().join("hop_le.txt"), b"ok", moc);
    let bi_khoa = trai_goc.path().join("bi_khoa");
    fs::create_dir(&bi_khoa).unwrap();
    ghi_file(&phai_goc.path().join("bi_khoa").join("rieng.txt"), b"123", moc);

    let khoa = Command::new("icacls").arg(&bi_khoa).args(["/deny", "*S-1-1-0:(RD)"]).output();
    let _mo_khoa = MoKhoa(&bi_khoa);
    if khoa.is_ok_and(|o| o.status.success()) && fs::read_dir(&bi_khoa).is_err() {
        let ket_qua = compare(trai_goc.path(), phai_goc.path(), &stop).unwrap();
        assert!(ket_qua.complete);
        assert_eq!(
            ket_qua.diffs,
            vec![
                Diff { rel: "bi_khoa".into(), status: Status::Unknown, is_folder: true, left_size: None, right_size: None },
                Diff { rel: "hop_le.txt".into(), status: Status::OnlyLeft, is_folder: false, left_size: Some(2), right_size: None },
            ]
        );
    }
}

#[test]
fn liet_ke_ca_muc_giong_nhau_khi_duoc_yeu_cau() {
    let (trai, phai) = (tempdir().unwrap(), tempdir().unwrap());
    let moc = moc_thoi_gian();
    for goc in [trai.path(), phai.path()] {
        ghi_file(&goc.join("con").join("a.txt"), b"1", moc);
        fs::create_dir(goc.join("rong")).unwrap();
    }
    let ket_qua = compare_as(trai.path(), phai.path(), Options { same: true, content: false }, &AtomicBool::new(false)).unwrap();
    let thay: Vec<_> = ket_qua.diffs.iter().map(|d| (d.rel.as_str(), d.status, d.is_folder)).collect();
    assert_eq!(thay, [("con", Status::Same, true), (r"con\a.txt", Status::Same, false), ("rong", Status::Same, true)]);
}

#[test]
fn so_noi_dung_khong_tin_gio_sua() {
    let (trai, phai) = (tempdir().unwrap(), tempdir().unwrap());
    let moc = moc_thoi_gian();
    let sau = moc + Duration::from_secs(60);
    // Same bytes, different time; then different bytes, same time; then both different.
    for (ten, a, b, gio) in [("a", b"xx", b"xx", sau), ("b", b"xx", b"xy", moc), ("c", b"xx", b"xy", sau)] {
        ghi_file(&trai.path().join(ten), a, moc);
        ghi_file(&phai.path().join(ten), b, gio);
    }
    ghi_file(&trai.path().join("khoa"), b"xx", moc);
    ghi_file(&phai.path().join("khoa"), b"xx", moc);
    let _giu = OpenOptions::new().write(true).share_mode(0).open(trai.path().join("khoa")).unwrap();

    let ket_qua = compare_as(trai.path(), phai.path(), Options { same: true, content: true }, &AtomicBool::new(false)).unwrap();
    let thay: Vec<_> = ket_qua.diffs.iter().map(|d| (d.rel.as_str(), d.status)).collect();
    assert_eq!(thay, [("a", Status::Same), ("b", Status::Different), ("c", Status::NewerRight), ("khoa", Status::Unknown)]);
}

#[test]
fn json_co_gio_sua_theo_mili_giay_unix() {
    let (trai, phai) = (tempdir().unwrap(), tempdir().unwrap());
    let moc = moc_thoi_gian();
    ghi_file(&trai.path().join("a.txt"), b"1", moc);
    let ket_qua = sfe_core::compare::compare(trai.path(), phai.path(), Options::default(), &AtomicBool::new(false)).unwrap();
    let ms = moc.duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
    assert_eq!(
        serde_json::to_value(&ket_qua.diffs[0]).unwrap(),
        json!({ "rel": "a.txt", "status": "onlyLeft", "isFolder": false, "leftSize": 1, "rightSize": null, "leftModifiedMs": ms, "rightModifiedMs": null })
    );
}
