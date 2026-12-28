use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use sfe_core::fileop::{FileOp, MoveItem, check_name, free_name, plan_paste};
use tempfile::tempdir;

#[test]
fn names_windows_refuses() {
    for bad in ["", "  ", ".", "..", "a\\b", "a/b", "a:b", "a*", "a?", "a\"", "a<", "a>", "a|", "a.", "a ", "con", "NUL", "a\tb"] {
        assert!(check_name(bad).is_err(), "{bad:?}");
    }
    for good in ["a", ".gitignore", "báo cáo (2).docx"] {
        assert!(check_name(good).is_ok(), "{good}");
    }
}

#[test]
fn free_name_counts_up() {
    let d = tempdir().unwrap();
    assert_eq!(free_name(d.path(), "Tệp mới", ".txt"), "Tệp mới.txt");
    fs::write(d.path().join("Tệp mới.txt"), "").unwrap();
    assert_eq!(free_name(d.path(), "Tệp mới", ".txt"), "Tệp mới (2).txt");
    fs::create_dir(d.path().join("Tệp mới (2).txt")).unwrap();
    assert_eq!(free_name(d.path(), "Tệp mới", ".txt"), "Tệp mới (3).txt");
}

#[test]
fn paste_splits_same_folder_items() {
    let paths = || vec![PathBuf::from(r"C:\Dich\a"), PathBuf::from(r"C:\khac\b")];
    let dest = Path::new(r"c:\dich");

    let cut = plan_paste(paths(), dest, true);
    assert_eq!(
        cut,
        vec![FileOp::Move { items: vec![MoveItem { from: r"C:\khac\b".into(), to_dir: dest.into(), name: None }] }]
    );

    let copy = plan_paste(paths(), dest, false);
    assert_eq!(
        copy,
        vec![
            FileOp::Copy { paths: vec![r"C:\khac\b".into()], dest: dest.into(), keep_both: false },
            FileOp::Copy { paths: vec![r"C:\Dich\a".into()], dest: dest.into(), keep_both: true },
        ]
    );
    assert!(plan_paste(vec![r"C:\Dich\a".into()], dest, true).is_empty());
}

#[test]
fn wire_keeps_non_unicode_names() {
    let path = PathBuf::from("C:\\x").join(OsString::from_wide(&[0x61, 0xD800]));
    let op = FileOp::Delete { paths: vec![path] };
    let text = serde_json::to_string(&op).unwrap();
    assert_eq!(serde_json::from_str::<FileOp>(&text).unwrap(), op);
}

#[test]
fn renaming_many_numbers_them_and_skips_taken_names() {
    let d = tempfile::tempdir().unwrap();
    let paths: Vec<_> = ["a.txt", "b.md", "c"].iter().map(|n| d.path().join(n)).collect();
    for path in &paths[..2] {
        std::fs::write(path, "x").unwrap();
    }
    std::fs::create_dir(&paths[2]).unwrap();
    std::fs::write(d.path().join("Ảnh (2).md"), "x").unwrap();
    let ops = sfe_core::fileop::plan_rename_many(&paths, "Ảnh");
    let names: Vec<String> = ops
        .into_iter()
        .map(|op| match op {
            FileOp::Rename { name, .. } => name,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(names, ["Ảnh (1).txt", "Ảnh (3).md", "Ảnh (4)"]);
}
