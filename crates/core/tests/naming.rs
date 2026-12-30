use std::collections::HashSet;
use std::fs;

use sfe_core::naming::{clean, from_text, unique};
use tempfile::tempdir;

#[test]
fn a_date_goes_in_front_of_the_first_real_line() {
    let text = "CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM\nĐộc lập - Tự do - Hạnh phúc\n\nHÓA ĐƠN TIỀN ĐIỆN\nMã: 0012345\nNgày 5 tháng 3 năm 2026";
    assert_eq!(from_text(text).as_deref(), Some("2026-03-05 HÓA ĐƠN TIỀN ĐIỆN"));
    assert_eq!(from_text("# Biên bản họp\nHọp lúc 31/12/2026").as_deref(), Some("2026-12-31 Biên bản họp"));
    assert_eq!(from_text("Kế hoạch 2026-04-01 quý hai").as_deref(), Some("Kế hoạch 2026-04-01 quý hai"));
    assert_eq!(from_text("Invoice from ACME\n99/99/2026").as_deref(), Some("Invoice from ACME"));
    assert_eq!(from_text("123 456\n---\nabc"), None);
}

#[test]
fn names_windows_refuses_are_repaired_or_dropped() {
    assert_eq!(clean("  a/b:  c*?.  ").as_deref(), Some("a b c"));
    assert_eq!(clean("..."), None);
    assert_eq!(clean("CON"), None);
    assert_eq!(clean("Con. Truyện ngắn"), None);
    assert!(clean(&"chữ ".repeat(60)).unwrap().chars().count() <= 70);
    assert!(clean(&"x".repeat(300)).unwrap().chars().count() <= 70);
}

#[test]
fn a_suggested_name_never_lands_on_another_file() {
    let d = tempdir().unwrap();
    for name in ["scan1.pdf", "scan2.pdf", "Hóa đơn.pdf"] {
        fs::write(d.path().join(name), "x").unwrap();
    }
    let mut taken = HashSet::new();
    assert_eq!(unique(&d.path().join("scan1.pdf"), "Hóa đơn", &mut taken), "Hóa đơn (2).pdf");
    assert_eq!(unique(&d.path().join("scan2.pdf"), "Hóa đơn", &mut taken), "Hóa đơn (3).pdf");
    // Its own current name does not count as a collision.
    assert_eq!(unique(&d.path().join("Hóa đơn.pdf"), "Hóa đơn", &mut HashSet::new()), "Hóa đơn.pdf");
}
