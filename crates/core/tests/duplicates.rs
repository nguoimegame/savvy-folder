use std::fs::{self, FileTimes, OpenOptions};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, UNIX_EPOCH};

use sfe_core::duplicates::find;
use sfe_core::path::exact;
use tempfile::tempdir;

const ATTR_HIDDEN: u32 = 0x2;
const ATTR_SYSTEM: u32 = 0x4;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetFileAttributesW(path: *const u16, attrs: u32) -> i32;
}

fn dat_thuoc_tinh(path: &Path, attrs: u32) {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    assert_ne!(unsafe { SetFileAttributesW(wide.as_ptr(), attrs) }, 0);
}

fn dat_thoi_gian_sua(path: &Path, ms: u64) {
    let file = OpenOptions::new().write(true).open(path).unwrap();
    let moc = UNIX_EPOCH + Duration::from_millis(ms);
    file.set_times(FileTimes::new().set_modified(moc)).unwrap();
}

fn tao_junction(lien_ket: &Path, dich: &Path) {
    let ok = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(lien_ket)
        .arg(dich)
        .output()
        .unwrap();
    assert!(ok.status.success(), "{ok:?}");
}

#[test]
fn tim_file_trung_de_quy_va_bo_qua_file_le_va_rong() {
    let d = tempdir().unwrap();
    fs::create_dir_all(d.path().join("con").join("sau")).unwrap();

    // Group of 3 identical files at different depths.
    let a = d.path().join("a.txt");
    let b = d.path().join("con").join("b.txt");
    let c = d.path().join("con").join("sau").join("c.txt");
    for p in [&a, &b, &c] {
        fs::write(p, b"noi dung trung lap").unwrap();
        dat_thoi_gian_sua(p, 1_700_000_000_000);
    }

    // Same-size files with different contents and unique files must not be grouped.
    fs::write(d.path().join("khac.txt"), b"noi dung khac nhau").unwrap();
    fs::write(d.path().join("don_le.txt"), b"chi mot minh").unwrap();

    // Empty files are always skipped even when multiple exist.
    fs::write(d.path().join("rong1.txt"), b"").unwrap();
    fs::write(d.path().join("con").join("rong2.txt"), b"").unwrap();

    let stop = AtomicBool::new(false);
    let found = find(d.path(), &stop);
    assert!(found.complete);
    assert_eq!(found.groups.len(), 1);

    let g = &found.groups[0];
    assert_eq!(g.size, b"noi dung trung lap".len() as u64);
    let duong_dan: Vec<&Path> = g.files.iter().map(|f| f.path.as_path()).collect();
    assert_eq!(duong_dan, vec![a.as_path(), b.as_path(), c.as_path()]);
    assert!(g.files.iter().all(|f| f.modified_ms == 1_700_000_000_000));
}

#[test]
fn phan_biet_file_lon_giong_64kib_dau_nhung_khac_phan_sau() {
    let d = tempdir().unwrap();
    let mut goc = vec![0x42u8; 200 * 1024];
    for (i, byte) in goc.iter_mut().enumerate() {
        *byte = (i % 251) as u8;
    }

    // Differs right at byte 65,536 (immediately after the first 64 KiB).
    let mut lech_ngay_sau_64k = goc.clone();
    lech_ngay_sau_64k[64 * 1024] ^= 0xFF;

    // Differs at the last byte of the file (final read chunk).
    let mut lech_cuoi = goc.clone();
    *lech_cuoi.last_mut().unwrap() ^= 0xFF;

    let giong1 = d.path().join("giong1.bin");
    let giong2 = d.path().join("giong2.bin");
    fs::write(&giong1, &goc).unwrap();
    fs::write(&giong2, &goc).unwrap();
    dat_thoi_gian_sua(&giong1, 1_700_000_000_000);
    dat_thoi_gian_sua(&giong2, 1_700_000_000_000);
    fs::write(d.path().join("lech_64k.bin"), &lech_ngay_sau_64k).unwrap();
    fs::write(d.path().join("lech_cuoi.bin"), &lech_cuoi).unwrap();

    // Also check the exact 64 KiB boundary case.
    let tron_64k = vec![0x11u8; 64 * 1024];
    let mut tron_64k_khac = tron_64k.clone();
    tron_64k_khac[64 * 1024 - 1] = 0x22;
    let vuak1 = d.path().join("tron1.bin");
    let vuak2 = d.path().join("tron2.bin");
    fs::write(&vuak1, &tron_64k).unwrap();
    fs::write(&vuak2, &tron_64k).unwrap();
    dat_thoi_gian_sua(&vuak1, 1_700_000_000_000);
    dat_thoi_gian_sua(&vuak2, 1_700_000_000_000);
    fs::write(d.path().join("tron_khac.bin"), &tron_64k_khac).unwrap();

    let found = find(d.path(), &AtomicBool::new(false));
    assert!(found.complete);
    assert_eq!(found.groups.len(), 2);

    assert_eq!(found.groups[0].size, goc.len() as u64);
    let paths0: Vec<PathBuf> = found.groups[0].files.iter().map(|f| f.path.clone()).collect();
    assert_eq!(paths0, vec![giong1, giong2]);

    assert_eq!(found.groups[1].size, tron_64k.len() as u64);
    let paths1: Vec<PathBuf> = found.groups[1].files.iter().map(|f| f.path.clone()).collect();
    assert_eq!(paths1, vec![vuak1, vuak2]);
}

#[test]
fn sap_xep_file_trong_nhom_cu_nhat_truoc_roi_theo_duong_dan() {
    let d = tempdir().unwrap();
    let moi = d.path().join("a_moi.txt");
    let trung_gio_b = d.path().join("b_trung_gio.txt");
    let trung_gio_a = d.path().join("a_trung_gio.txt");
    let cu_nhat = d.path().join("z_cu_nhat.txt");

    for p in [&moi, &trung_gio_b, &trung_gio_a, &cu_nhat] {
        fs::write(p, b"cung mot noi dung").unwrap();
    }
    dat_thoi_gian_sua(&cu_nhat, 1_600_000_000_000);
    dat_thoi_gian_sua(&trung_gio_a, 1_650_000_000_000);
    dat_thoi_gian_sua(&trung_gio_b, 1_650_000_000_000);
    dat_thoi_gian_sua(&moi, 1_700_000_000_000);

    let found = find(d.path(), &AtomicBool::new(false));
    assert!(found.complete);
    assert_eq!(found.groups.len(), 1);
    let paths: Vec<&Path> = found.groups[0].files.iter().map(|f| f.path.as_path()).collect();
    assert_eq!(
        paths,
        vec![cu_nhat.as_path(), trung_gio_a.as_path(), trung_gio_b.as_path(), moi.as_path()]
    );
}

#[test]
fn sap_xep_nhom_theo_dung_luong_lang_phi_giam_dan() {
    let d = tempdir().unwrap();

    // 2 files x 500 B => 500 B wasted.
    let du_lieu_500 = vec![1u8; 500];
    fs::write(d.path().join("n500_1.bin"), &du_lieu_500).unwrap();
    fs::write(d.path().join("n500_2.bin"), &du_lieu_500).unwrap();

    // 4 files x 200 B => 600 B wasted (more than the 500 B group despite smaller individual files).
    let du_lieu_200 = vec![2u8; 200];
    for i in 1..=4 {
        fs::write(d.path().join(format!("n200_{i}.bin")), &du_lieu_200).unwrap();
    }

    // 3 files x 100 B => 200 B wasted.
    let du_lieu_100 = vec![3u8; 100];
    for i in 1..=3 {
        fs::write(d.path().join(format!("n100_{i}.bin")), &du_lieu_100).unwrap();
    }

    // 2 files x 1000 B => 1000 B wasted.
    let du_lieu_1000 = vec![4u8; 1000];
    fs::write(d.path().join("n1000_1.bin"), &du_lieu_1000).unwrap();
    fs::write(d.path().join("n1000_2.bin"), &du_lieu_1000).unwrap();

    let found = find(d.path(), &AtomicBool::new(false));
    assert!(found.complete);
    let kich_thuoc: Vec<u64> = found.groups.iter().map(|g| g.size).collect();
    assert_eq!(kich_thuoc, vec![1000, 200, 500, 100]);
}

#[test]
fn bo_qua_muc_an_he_thong_va_moi_thu_ben_trong() {
    let d = tempdir().unwrap();

    // Regular file compared against hidden and system files.
    fs::write(d.path().join("thuong_an.txt"), b"noi dung an").unwrap();
    let file_an = d.path().join("an.txt");
    fs::write(&file_an, b"noi dung an").unwrap();
    dat_thuoc_tinh(&file_an, ATTR_HIDDEN);

    fs::write(d.path().join("thuong_ht.txt"), b"noi dung he thong").unwrap();
    let file_ht = d.path().join("he_thong.txt");
    fs::write(&file_ht, b"noi dung he thong").unwrap();
    dat_thuoc_tinh(&file_ht, ATTR_SYSTEM);

    // Hidden and system folders containing duplicate pairs are skipped completely.
    let dir_an = d.path().join("thu_muc_an");
    fs::create_dir(&dir_an).unwrap();
    fs::write(dir_an.join("x1.txt"), b"ben trong an").unwrap();
    fs::write(dir_an.join("x2.txt"), b"ben trong an").unwrap();
    dat_thuoc_tinh(&dir_an, ATTR_HIDDEN);

    let dir_ht = d.path().join("thu_muc_ht");
    fs::create_dir(&dir_ht).unwrap();
    fs::write(dir_ht.join("y1.txt"), b"ben trong ht").unwrap();
    fs::write(dir_ht.join("y2.txt"), b"ben trong ht").unwrap();
    dat_thuoc_tinh(&dir_ht, ATTR_SYSTEM);

    let found = find(d.path(), &AtomicBool::new(false));
    assert!(found.complete);
    assert!(found.groups.is_empty(), "không được gom mục ẩn/hệ thống: {found:?}");
}

#[test]
fn bo_qua_junction_va_khong_bi_lap_vo_han() {
    let d = tempdir().unwrap();
    let ngoai = tempdir().unwrap();

    fs::create_dir(d.path().join("goc")).unwrap();
    fs::write(d.path().join("goc").join("mot.bin"), b"du lieu duy nhat").unwrap();
    fs::write(ngoai.path().join("ban_sao.bin"), b"du lieu duy nhat").unwrap();

    // Junction pointing to an external folder and junction looping back to the root.
    let link_ngoai = d.path().join("link_ngoai");
    let link_vong = d.path().join("goc").join("vong_lap");
    tao_junction(&link_ngoai, ngoai.path());
    tao_junction(&link_vong, d.path());

    let found = find(d.path(), &AtomicBool::new(false));
    fs::remove_dir(&link_vong).unwrap();
    fs::remove_dir(&link_ngoai).unwrap();

    assert!(found.complete);
    assert!(found.groups.is_empty(), "không được đi qua junction: {found:?}");
}

#[test]
fn bo_qua_file_khong_doc_duoc_trong_im_lang() {
    let d = tempdir().unwrap();
    let doc1 = d.path().join("doc1.bin");
    let doc2 = d.path().join("doc2.bin");
    let bi_khoa = d.path().join("bi_khoa.bin");
    for p in [&doc1, &doc2, &bi_khoa] {
        fs::write(p, b"nhom co ba file").unwrap();
        dat_thoi_gian_sua(p, 1_700_000_000_000);
    }

    let don_le = d.path().join("don_le.bin");
    let khoa_le = d.path().join("khoa_le.bin");
    fs::write(&don_le, b"cap co mot file bi khoa").unwrap();
    fs::write(&khoa_le, b"cap co mot file bi khoa").unwrap();

    // Open exclusively (share_mode = 0) to block all other reads on Windows.
    let giu_1 = OpenOptions::new().read(true).write(true).share_mode(0).open(&bi_khoa).unwrap();
    let giu_2 = OpenOptions::new().read(true).write(true).share_mode(0).open(&khoa_le).unwrap();

    let found = find(d.path(), &AtomicBool::new(false));
    drop(giu_1);
    drop(giu_2);

    assert!(found.complete);
    assert_eq!(found.groups.len(), 1);
    let paths: Vec<PathBuf> = found.groups[0].files.iter().map(|f| f.path.clone()).collect();
    assert_eq!(paths, vec![doc1, doc2]);
}

#[test]
fn dung_khi_co_lenh_stop() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("a.txt"), b"trung").unwrap();
    fs::write(d.path().join("b.txt"), b"trung").unwrap();

    let found = find(d.path(), &AtomicBool::new(true));
    assert!(!found.complete);
    assert!(found.groups.is_empty());

    // Even for an empty folder, complete must be false if stop is already set.
    let rong = tempdir().unwrap();
    let found_rong = find(rong.path(), &AtomicBool::new(true));
    assert!(!found_rong.complete);
    assert!(found_rong.groups.is_empty());
}

#[test]
fn thu_muc_rong_hoac_khong_ton_tai() {
    let d = tempdir().unwrap();
    let found = find(d.path(), &AtomicBool::new(false));
    assert!(found.complete);
    assert!(found.groups.is_empty());

    let mat = find(&d.path().join("khong_ton_tai"), &AtomicBool::new(false));
    assert!(mat.complete);
    assert!(mat.groups.is_empty());
}

#[test]
fn duong_dan_co_dau_cham_cuoi_van_doc_duoc_va_tra_ve_dang_thuong() {
    let d = tempdir().unwrap();
    let thu_muc_dac_biet = d.path().join("ten_cham.");
    let f1 = thu_muc_dac_biet.join("a.txt");
    let f2 = thu_muc_dac_biet.join("b.txt");

    fs::create_dir(exact(&thu_muc_dac_biet)).unwrap();
    fs::write(exact(&f1), b"noi dung dac biet").unwrap();
    fs::write(exact(&f2), b"noi dung dac biet").unwrap();
    dat_thoi_gian_sua(&exact(&f1), 1_700_000_000_000);
    dat_thoi_gian_sua(&exact(&f2), 1_700_000_000_000);

    let found = find(d.path(), &AtomicBool::new(false));

    // Clean up oddly named folder via `exact` before `TempDir` drops.
    fs::remove_file(exact(&f1)).unwrap();
    fs::remove_file(exact(&f2)).unwrap();
    fs::remove_dir(exact(&thu_muc_dac_biet)).unwrap();

    assert!(found.complete);
    assert_eq!(found.groups.len(), 1);
    let paths: Vec<&Path> = found.groups[0].files.iter().map(|f| f.path.as_path()).collect();
    assert_eq!(paths, vec![f1.as_path(), f2.as_path()]);
    assert!(paths.iter().all(|p| !p.to_string_lossy().starts_with(r"\\?\")));
}
