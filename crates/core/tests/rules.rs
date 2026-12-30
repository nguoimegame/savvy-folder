use std::fs;
use std::path::Path;

use sfe_core::rules::{SortRule, check, plan};
use tempfile::tempdir;

fn rule(dir: &Path, dest: &str) -> SortRule {
    SortRule { name: "Hóa đơn".into(), folder: dir.into(), ext: "pdf; TXT".into(), dest: dest.into(), ..Default::default() }
}

fn names(dir: &Path, rules: &[SortRule], now: i64) -> Vec<String> {
    plan(dir, rules, now, |p| fs::read_to_string(p).unwrap_or_default()).unwrap().into_iter().map(|p| p.name).collect()
}

const FAR: i64 = 9_000_000_000_000;

#[test]
fn every_condition_has_to_match_and_only_direct_files_count() {
    let d = tempdir().unwrap();
    fs::create_dir(d.path().join("con")).unwrap();
    for (name, text) in [("hoa don 1.txt", "Tiền ĐIỆN tháng 3"), ("hoa don 2.txt", "tiền nước"), ("khac.txt", "tiền điện"), ("hoa don 3.doc", "tiền điện"), ("con/hoa don 4.txt", "tiền điện")] {
        fs::write(d.path().join(name), text).unwrap();
    }
    let mut r = rule(d.path(), "Điện");
    r.name_has = "Hóa Đơn".into();
    r.text_has = "tien dien".into();
    assert_eq!(names(d.path(), &[r.clone()], FAR), ["hoa don 1.txt"]);
    // Not old enough yet, so do not suggest.
    r.older_days = 30;
    assert!(names(d.path(), &[r], 0).is_empty());
}

#[test]
fn the_first_rule_wins_and_dates_fill_the_folder_name() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "x").unwrap();
    let modified = fs::metadata(d.path().join("a.txt")).unwrap().modified().unwrap();
    let ms = modified.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let (year, month, _) = sfe_core::clock::local_date(ms);
    let planned = plan(d.path(), &[rule(d.path(), "{nam}/{thang}"), rule(d.path(), "Khác")], FAR, |_| String::new()).unwrap();
    assert_eq!(planned.len(), 1);
    assert_eq!(planned[0].to, d.path().join(year.to_string()).join(format!("{month:02}")));
}

#[test]
fn rules_of_other_folders_do_nothing_and_content_is_read_only_when_needed() {
    let d = tempdir().unwrap();
    let other = tempdir().unwrap();
    fs::write(d.path().join("a.bin"), "x").unwrap();
    let mut r = rule(d.path(), "X");
    r.text_has = "x".into();
    assert!(plan(d.path(), &[r], FAR, |_| panic!("đuôi không khớp thì không đọc")).unwrap().is_empty());
    assert!(names(d.path(), &[rule(other.path(), "X")], FAR).is_empty());
}

#[test]
fn text_split_over_lines_still_matches() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "HỢP ĐỒNG\n   THUÊ NHÀ").unwrap();
    let mut r = rule(d.path(), "Nhà");
    r.text_has = "hợp đồng  thuê".into();
    assert_eq!(names(d.path(), &[r], FAR), ["a.txt"]);
}

#[test]
fn unsafe_or_empty_rules_are_refused() {
    let d = tempdir().unwrap();
    assert!(check(&rule(d.path(), "Đích")).is_ok());
    assert!(check(&rule(d.path(), r"D:\Kho")).is_ok());
    for dest in ["", "  ", r"..\ngoài", r"a\..\..\b", ".", r"\gốc", "C:tương đối", "Hóa đơn: 2026", "Điện?", r"D:\Kho|1"] {
        assert!(check(&rule(d.path(), dest)).is_err(), "{dest}");
    }
    let mut everything = rule(d.path(), "X");
    everything.ext = " ".into();
    assert!(check(&everything).is_err());
}

#[test]
fn names_windows_would_misread_are_never_moved() {
    let d = tempdir().unwrap();
    let odd = format!(r"\\?\{}\a.txt.", d.path().display());
    fs::write(&odd, "x").unwrap();
    assert!(names(d.path(), &[rule(d.path(), "X")], FAR).is_empty());
    assert!(check(&rule(d.path(), "Hóa đơn.")).is_err());
    assert!(check(&rule(d.path(), "CON")).is_err());
}

#[test]
fn a_rule_whose_destination_is_the_folder_itself_plans_nothing() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("a.txt"), "x").unwrap();
    let modified = fs::metadata(d.path().join("a.txt")).unwrap().modified().unwrap();
    let (year, ..) = sfe_core::clock::local_date(modified.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64);
    let here = d.path().join(year.to_string());
    fs::create_dir(&here).unwrap();
    fs::write(here.join("b.txt"), "x").unwrap();
    let dest = d.path().join("{nam}");
    assert!(names(&here, &[rule(&here, &dest.to_string_lossy())], FAR).is_empty());
}
