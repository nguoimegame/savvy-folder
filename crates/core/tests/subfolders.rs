use std::fs;
use std::process::Command;

use sfe_core::places::subfolders;

#[test]
fn lists_folders_by_prefix_in_name_order() {
    let d = tempfile::tempdir().unwrap();
    for name in ["Mua 10", "mua 2", "Khac", ".git"] {
        fs::create_dir(d.path().join(name)).unwrap();
    }
    fs::write(d.path().join("muon.txt"), "").unwrap();
    assert_eq!(subfolders(d.path(), "mu", false, 10), ["mua 2", "Mua 10"]);
    assert_eq!(subfolders(d.path(), "", false, 2), [".git", "Khac"]);
    assert!(subfolders(&d.path().join("vang"), "", false, 10).is_empty());
}

#[test]
fn hidden_folders_show_only_when_asked_for() {
    let d = tempfile::tempdir().unwrap();
    for name in ["an", ".an"] {
        let path = d.path().join(name);
        fs::create_dir(&path).unwrap();
        assert!(Command::new("attrib").arg("+h").arg(&path).status().unwrap().success());
    }
    assert!(subfolders(d.path(), "", false, 10).is_empty());
    assert_eq!(subfolders(d.path(), "", true, 10).len(), 2);
    assert_eq!(subfolders(d.path(), ".", false, 10), [".an"]);
}
