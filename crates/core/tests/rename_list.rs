use std::fs;
use std::path::PathBuf;

use sfe_core::fileop::{FileOp, plan_rename_list};

fn setup(tag: &str) -> (PathBuf, Vec<PathBuf>) {
    let dir = std::env::temp_dir().join(format!("sfe-rename-list-{tag}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let paths = ["a.txt", "b.txt", "khác.txt"].map(|n| dir.join(n));
    paths.iter().for_each(|p| fs::write(p, "").unwrap());
    (dir, paths[..2].to_vec())
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn renames_only_what_changes_including_case_only() {
    let (dir, paths) = setup("ok");
    let ops = plan_rename_list(&paths, &names(&["A.txt", "b.txt"])).unwrap();
    assert!(matches!(&ops[..], [FileOp::Rename { name, .. }] if name == "A.txt"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refuses_bad_names_duplicates_and_names_already_taken() {
    let (dir, paths) = setup("bad");
    for wrong in [["x?.txt", "y.txt"], ["same.txt", "SAME.txt"], ["khác.txt", "y.txt"], ["b.txt", "c.txt"], ["", "y.txt"]] {
        assert!(plan_rename_list(&paths, &names(&wrong)).is_err(), "{wrong:?}");
    }
    assert!(plan_rename_list(&paths, &names(&["only-one.txt"])).is_err());
    fs::remove_dir_all(dir).unwrap();
}
