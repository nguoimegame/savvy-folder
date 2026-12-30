use std::fs::{self, File, FileTimes, OpenOptions};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sfe_core::copyqueue::{Control, copy};
use sfe_core::path::exact;
use tempfile::tempdir;

const MOT_MIB: usize = 1024 * 1024;

fn dat_gio_sua(path: &Path, mtime: SystemTime) {
    let file = OpenOptions::new().write(true).open(path).unwrap();
    file.set_times(FileTimes::new().set_modified(mtime)).unwrap();
}

#[test]
fn chep_file_don_va_nhieu_khoi_giu_gio_sua() {
    let nguon = tempdir().unwrap();
    let dich = tempdir().unwrap();

    let nho = nguon.path().join("nho.txt");
    let rong = nguon.path().join("rong.dat");
    let lon = nguon.path().join("lon.bin");

    let du_lieu_lon: Vec<u8> = (0..(2 * MOT_MIB + 345)).map(|i| (i % 251) as u8).collect();
    fs::write(&nho, b"xin chao").unwrap();
    fs::write(&rong, b"").unwrap();
    fs::write(&lon, &du_lieu_lon).unwrap();

    let gio_nho = UNIX_EPOCH + Duration::from_secs(1_700_000_100);
    let gio_rong = UNIX_EPOCH + Duration::from_secs(1_690_000_200);
    let gio_lon = UNIX_EPOCH + Duration::from_secs(1_680_000_300);
    dat_gio_sua(&nho, gio_nho);
    dat_gio_sua(&rong, gio_rong);
    dat_gio_sua(&lon, gio_lon);

    let control = Control::default();
    let outcome = copy(&[nho, rong, lon], dich.path(), &control);

    assert!(!outcome.cancelled);
    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
    assert_eq!(
        outcome.created,
        vec![
            dich.path().join("nho.txt"),
            dich.path().join("rong.dat"),
            dich.path().join("lon.bin"),
        ]
    );

    assert_eq!(fs::read(dich.path().join("nho.txt")).unwrap(), b"xin chao");
    assert_eq!(fs::read(dich.path().join("rong.dat")).unwrap(), b"");
    assert_eq!(fs::read(dich.path().join("lon.bin")).unwrap(), du_lieu_lon);

    assert_eq!(fs::metadata(dich.path().join("nho.txt")).unwrap().modified().unwrap(), gio_nho);
    assert_eq!(fs::metadata(dich.path().join("rong.dat")).unwrap().modified().unwrap(), gio_rong);
    assert_eq!(fs::metadata(dich.path().join("lon.bin")).unwrap().modified().unwrap(), gio_lon);

    let tong = (b"xin chao".len() + du_lieu_lon.len()) as u64;
    assert_eq!(control.total_bytes.load(Ordering::Relaxed), tong);
    assert_eq!(control.done_bytes.load(Ordering::Relaxed), tong);
}

#[test]
fn chep_thu_muc_de_quy_va_thu_muc_rong() {
    let nguon = tempdir().unwrap();
    let dich = tempdir().unwrap();

    let goc = nguon.path().join("du_an");
    fs::create_dir_all(goc.join("con").join("sau")).unwrap();
    fs::create_dir(goc.join("rong")).unwrap();

    let f1 = goc.join("a.txt");
    let f2 = goc.join("con").join("sau").join("b.txt");
    fs::write(&f1, b"noi dung mot").unwrap();
    fs::write(&f2, b"noi dung hai dai hon").unwrap();

    let gio_cu = UNIX_EPOCH + Duration::from_secs(1_710_000_000);
    dat_gio_sua(&f2, gio_cu);

    let control = Control::default();
    let outcome = copy(&[goc], dich.path(), &control);

    assert!(!outcome.cancelled);
    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
    // `created` only lists top-level destination items.
    assert_eq!(outcome.created, vec![dich.path().join("du_an")]);

    let dich_goc = dich.path().join("du_an");
    assert_eq!(fs::read(dich_goc.join("a.txt")).unwrap(), b"noi dung mot");
    assert_eq!(
        fs::read(dich_goc.join("con").join("sau").join("b.txt")).unwrap(),
        b"noi dung hai dai hon"
    );
    assert_eq!(
        fs::metadata(dich_goc.join("con").join("sau").join("b.txt"))
            .unwrap()
            .modified()
            .unwrap(),
        gio_cu
    );
    assert!(dich_goc.join("rong").is_dir());

    let tong = (b"noi dung mot".len() + b"noi dung hai dai hon".len()) as u64;
    assert_eq!(control.total_bytes.load(Ordering::Relaxed), tong);
    assert_eq!(control.done_bytes.load(Ordering::Relaxed), tong);
}

#[test]
fn khong_ghi_de_khi_trung_ten_file_va_thu_muc() {
    let nguon_a = tempdir().unwrap();
    let nguon_b = tempdir().unwrap();
    let dich = tempdir().unwrap();

    // Pre-create colliding items at the destination.
    fs::write(dich.path().join("bao cao.txt"), b"ban goc").unwrap();
    fs::write(dich.path().join("bao cao (2).txt"), b"ban hai").unwrap();
    fs::write(dich.path().join("README"), b"readme cu").unwrap();
    fs::write(dich.path().join(".env"), b"env cu").unwrap();
    fs::create_dir(dich.path().join("ban.1.0")).unwrap();
    fs::write(dich.path().join("ban.1.0").join("giu.txt"), b"khong mat").unwrap();

    let f_bao_cao = nguon_a.path().join("bao cao.txt");
    let f_readme = nguon_a.path().join("README");
    let f_env = nguon_a.path().join(".env");
    let d_ban = nguon_a.path().join("ban.1.0");
    let f_trung_a = nguon_a.path().join("trung.txt");
    let f_trung_b = nguon_b.path().join("trung.txt");

    fs::write(&f_bao_cao, b"ban moi").unwrap();
    fs::write(&f_readme, b"readme moi").unwrap();
    fs::write(&f_env, b"env moi").unwrap();
    fs::create_dir(&d_ban).unwrap();
    fs::write(d_ban.join("moi.txt"), b"du lieu moi").unwrap();
    fs::write(&f_trung_a, b"tu a").unwrap();
    fs::write(&f_trung_b, b"tu b").unwrap();

    let control = Control::default();
    let outcome = copy(
        &[f_bao_cao, f_readme, f_env, d_ban, f_trung_a, f_trung_b],
        dich.path(),
        &control,
    );

    assert!(!outcome.cancelled);
    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
    assert_eq!(
        outcome.created,
        vec![
            dich.path().join("bao cao (3).txt"),
            dich.path().join("README (2)"),
            dich.path().join(".env (2)"),
            dich.path().join("ban.1.0 (2)"),
            dich.path().join("trung.txt"),
            dich.path().join("trung (2).txt"),
        ]
    );

    // Existing files and folders are not overwritten.
    assert_eq!(fs::read(dich.path().join("bao cao.txt")).unwrap(), b"ban goc");
    assert_eq!(fs::read(dich.path().join("bao cao (2).txt")).unwrap(), b"ban hai");
    assert_eq!(fs::read(dich.path().join("README")).unwrap(), b"readme cu");
    assert_eq!(fs::read(dich.path().join(".env")).unwrap(), b"env cu");
    assert_eq!(fs::read(dich.path().join("ban.1.0").join("giu.txt")).unwrap(), b"khong mat");

    // New copies have the expected contents.
    assert_eq!(fs::read(dich.path().join("bao cao (3).txt")).unwrap(), b"ban moi");
    assert_eq!(fs::read(dich.path().join("README (2)")).unwrap(), b"readme moi");
    assert_eq!(fs::read(dich.path().join(".env (2)")).unwrap(), b"env moi");
    assert_eq!(fs::read(dich.path().join("ban.1.0 (2)").join("moi.txt")).unwrap(), b"du lieu moi");
    assert_eq!(fs::read(dich.path().join("trung.txt")).unwrap(), b"tu a");
    assert_eq!(fs::read(dich.path().join("trung (2).txt")).unwrap(), b"tu b");

    // Copying a file into its own parent folder must create a copy instead of overwriting.
    let ban_sao_tai_cho = copy(&[dich.path().join("bao cao.txt")], dich.path(), &Control::default());
    assert!(ban_sao_tai_cho.failed.is_empty());
    assert_eq!(ban_sao_tai_cho.created, vec![dich.path().join("bao cao (4).txt")]);
    assert_eq!(fs::read(dich.path().join("bao cao (4).txt")).unwrap(), b"ban goc");
}

#[test]
fn tu_choi_chep_thu_muc_vao_chinh_no_hoac_thu_muc_con() {
    let goc = tempdir().unwrap();
    let thu_muc = goc.path().join("ThuMuc");
    let thu_muc_con = thu_muc.join("con").join("sau");
    let thu_muc_khac = goc.path().join("ThuMucKhac");
    fs::create_dir_all(&thu_muc_con).unwrap();
    fs::create_dir(&thu_muc_khac).unwrap();
    fs::write(thu_muc.join("x.txt"), b"12345").unwrap();

    // Copy into itself.
    let ctrl_chinh = Control::default();
    let kq_chinh = copy(&[thu_muc.clone()], &thu_muc, &ctrl_chinh);
    assert!(!kq_chinh.cancelled);
    assert!(kq_chinh.created.is_empty());
    assert_eq!(kq_chinh.failed.len(), 1);
    assert_eq!(kq_chinh.failed[0].0, thu_muc);
    assert_eq!(ctrl_chinh.total_bytes.load(Ordering::Relaxed), 0);

    // Copy into a deeply nested subfolder with differing case.
    let thu_muc_thuong = goc.path().join("thumuc");
    let file_hop_le = goc.path().join("hop_le.txt");
    fs::write(&file_hop_le, b"ok").unwrap();
    let ctrl_con = Control::default();
    let kq_con = copy(&[thu_muc_thuong.clone(), file_hop_le.clone()], &thu_muc_con, &ctrl_con);
    assert!(!kq_con.cancelled);
    assert_eq!(kq_con.failed.len(), 1);
    assert_eq!(kq_con.failed[0].0, thu_muc_thuong);
    assert_eq!(kq_con.created, vec![thu_muc_con.join("hop_le.txt")]);
    assert_eq!(ctrl_con.total_bytes.load(Ordering::Relaxed), 2);
    assert_eq!(ctrl_con.done_bytes.load(Ordering::Relaxed), 2);

    // Sibling folder sharing a name prefix must still copy normally.
    let kq_anh_em = copy(&[thu_muc.clone()], &thu_muc_khac, &Control::default());
    assert!(kq_anh_em.failed.is_empty(), "{:?}", kq_anh_em.failed);
    assert_eq!(kq_anh_em.created, vec![thu_muc_khac.join("ThuMuc")]);
    assert_eq!(fs::read(thu_muc_khac.join("ThuMuc").join("x.txt")).unwrap(), b"12345");
}

#[test]
fn bo_qua_junction_cap_cao_va_junction_vong_lap_ben_trong() {
    let ngoai = tempdir().unwrap();
    let nguon = tempdir().unwrap();
    let dich = tempdir().unwrap();

    fs::write(ngoai.path().join("bi_mat.txt"), b"khong chep").unwrap();

    // Top-level junction.
    let lien_ket_ngoai = nguon.path().join("lien_ket_ngoai");
    let ok = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&lien_ket_ngoai)
        .arg(ngoai.path())
        .output()
        .unwrap();
    assert!(ok.status.success());

    // Folder containing a real file and a junction pointing back to itself.
    let cay = nguon.path().join("cay");
    fs::create_dir(&cay).unwrap();
    fs::write(cay.join("that.txt"), b"noi dung that").unwrap();
    let vong_lap = cay.join("vong_lap");
    let ok = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&vong_lap)
        .arg(&cay)
        .output()
        .unwrap();
    assert!(ok.status.success());

    let control = Control::default();
    let outcome = copy(&[lien_ket_ngoai.clone(), cay.clone()], dich.path(), &control);

    // Remove junctions before deleting the temp folder.
    fs::remove_dir(&lien_ket_ngoai).unwrap();
    fs::remove_dir(&vong_lap).unwrap();

    assert!(!outcome.cancelled);
    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
    assert_eq!(outcome.created, vec![dich.path().join("cay")]);
    assert!(!dich.path().join("lien_ket_ngoai").exists());
    assert!(!dich.path().join("cay").join("vong_lap").exists());
    assert_eq!(fs::read(dich.path().join("cay").join("that.txt")).unwrap(), b"noi dung that");
    assert_eq!(control.total_bytes.load(Ordering::Relaxed), b"noi dung that".len() as u64);
    assert_eq!(control.done_bytes.load(Ordering::Relaxed), b"noi dung that".len() as u64);
}

#[test]
fn tam_dung_va_tiep_tuc() {
    let nguon = tempdir().unwrap();
    let dich = tempdir().unwrap();

    let src = nguon.path().join("du_lieu.bin");
    let payload = vec![0x3Cu8; MOT_MIB + 512];
    fs::write(&src, &payload).unwrap();

    let control = Arc::new(Control::default());
    control.paused.store(true, Ordering::Release);

    let src_clone = src.clone();
    let dich_path = dich.path().to_path_buf();
    let ctrl_clone = Arc::clone(&control);
    let worker = thread::spawn(move || copy(&[src_clone], &dich_path, &ctrl_clone));

    // `total_bytes` must be computed before copying starts, even while paused.
    let han = Instant::now() + Duration::from_secs(3);
    while control.total_bytes.load(Ordering::Acquire) == 0 && Instant::now() < han {
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(control.total_bytes.load(Ordering::Acquire), payload.len() as u64);

    // No bytes may be copied while paused.
    thread::sleep(Duration::from_millis(150));
    assert_eq!(control.done_bytes.load(Ordering::Acquire), 0);
    assert!(!dich.path().join("du_lieu.bin").exists());

    // Resume to finish copying.
    control.paused.store(false, Ordering::Release);
    let outcome = worker.join().unwrap();
    assert!(!outcome.cancelled);
    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
    assert_eq!(outcome.created, vec![dich.path().join("du_lieu.bin")]);
    assert_eq!(control.done_bytes.load(Ordering::Acquire), payload.len() as u64);
    assert_eq!(fs::read(dich.path().join("du_lieu.bin")).unwrap(), payload);
}

#[test]
fn huy_khi_dang_tam_dung() {
    let nguon = tempdir().unwrap();
    let dich = tempdir().unwrap();

    let src = nguon.path().join("cho_huy.bin");
    fs::write(&src, b"du lieu").unwrap();

    let control = Arc::new(Control::default());
    control.paused.store(true, Ordering::Release);

    let src_clone = src.clone();
    let dich_path = dich.path().to_path_buf();
    let ctrl_clone = Arc::clone(&control);
    let worker = thread::spawn(move || copy(&[src_clone], &dich_path, &ctrl_clone));

    let han = Instant::now() + Duration::from_secs(3);
    while control.total_bytes.load(Ordering::Acquire) == 0 && Instant::now() < han {
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(control.total_bytes.load(Ordering::Acquire), b"du lieu".len() as u64);

    // Cancel while keeping `paused = true`.
    let luc_huy = Instant::now();
    control.cancelled.store(true, Ordering::Release);
    let outcome = worker.join().unwrap();

    assert!(luc_huy.elapsed() < Duration::from_secs(2));
    assert!(outcome.cancelled);
    assert!(outcome.created.is_empty());
    assert!(outcome.failed.is_empty());
    assert!(!dich.path().join("cho_huy.bin").exists());
}

#[test]
fn huy_giua_chung_xoa_file_dang_do_va_giu_file_da_xong() {
    let nguon = tempdir().unwrap();
    let dich = tempdir().unwrap();

    let mot = nguon.path().join("mot.bin");
    let hai = nguon.path().join("hai.bin");
    let du_lieu_mot = vec![0x5Au8; MOT_MIB];
    fs::write(&mot, &du_lieu_mot).unwrap();
    let f_hai = File::create(&hai).unwrap();
    f_hai.set_len(64 * MOT_MIB as u64).unwrap();
    drop(f_hai);

    let control = Arc::new(Control::default());
    let xong = Arc::new(AtomicBool::new(false));

    let ctrl_clone = Arc::clone(&control);
    let xong_clone = Arc::clone(&xong);
    let dich_path = dich.path().to_path_buf();
    let sources = vec![mot, hai];
    let worker = thread::spawn(move || {
        let kq = copy(&sources, &dich_path, &ctrl_clone);
        xong_clone.store(true, Ordering::Release);
        kq
    });

    // Wait for the first file to finish and the second to write at least one chunk before canceling.
    while control.done_bytes.load(Ordering::Relaxed) <= MOT_MIB as u64 {
        if xong.load(Ordering::Acquire) {
            break;
        }
        std::hint::spin_loop();
    }
    control.cancelled.store(true, Ordering::Release);

    let outcome = worker.join().unwrap();
    assert!(outcome.cancelled);
    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
    assert_eq!(outcome.created, vec![dich.path().join("mot.bin")]);
    assert_eq!(fs::read(dich.path().join("mot.bin")).unwrap(), du_lieu_mot);
    assert!(!dich.path().join("hai.bin").exists());
}

#[test]
fn bao_loi_khi_nguon_hoac_dich_khong_hop_le() {
    let nguon = tempdir().unwrap();
    let dich = tempdir().unwrap();

    // Empty list.
    let kq_rong = copy(&[], dich.path(), &Control::default());
    assert!(!kq_rong.cancelled);
    assert!(kq_rong.created.is_empty());
    assert!(kq_rong.failed.is_empty());

    // One nonexistent source alongside a valid source.
    let mat = nguon.path().join("khong_co.txt");
    let co = nguon.path().join("co.txt");
    fs::write(&co, b"ton tai").unwrap();
    let kq = copy(&[mat.clone(), co.clone()], dich.path(), &Control::default());
    assert!(!kq.cancelled);
    assert_eq!(kq.created, vec![dich.path().join("co.txt")]);
    assert_eq!(kq.failed.len(), 1);
    assert_eq!(kq.failed[0].0, mat);

    // Nonexistent destination.
    let dich_khong_co = dich.path().join("chua_tao");
    let kq_dich_mat = copy(&[co.clone()], &dich_khong_co, &Control::default());
    assert!(kq_dich_mat.created.is_empty());
    assert_eq!(kq_dich_mat.failed.len(), 1);
    assert_eq!(kq_dich_mat.failed[0].0, co);

    // Destination is a regular file instead of a folder.
    let dich_la_file = dich.path().join("la_file.txt");
    fs::write(&dich_la_file, b"x").unwrap();
    let kq_dich_file = copy(&[co.clone()], &dich_la_file, &Control::default());
    assert!(kq_dich_file.created.is_empty());
    assert_eq!(kq_dich_file.failed.len(), 1);
    assert_eq!(kq_dich_file.failed[0].0, co);
}

#[test]
fn chep_file_co_ten_nhap_nhang_bang_duong_dan_chinh_xac() {
    let nguon = tempdir().unwrap();
    let dich = tempdir().unwrap();

    let file_cham = nguon.path().join("cuoi_cham.");
    fs::write(exact(&file_cham), b"cham cuoi").unwrap();

    let outcome = copy(&[file_cham.clone()], dich.path(), &Control::default());
    let dich_cham = dich.path().join("cuoi_cham.");

    let noi_dung = fs::read(exact(&dich_cham)).unwrap();
    // Delete oddly named file via `exact` before cleaning up the temp folder.
    fs::remove_file(exact(&file_cham)).unwrap();
    fs::remove_file(exact(&dich_cham)).unwrap();

    assert!(!outcome.cancelled);
    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
    assert_eq!(outcome.created, vec![dich_cham]);
    assert_eq!(noi_dung, b"cham cuoi");
}
