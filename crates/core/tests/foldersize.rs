use std::fs;

use sfe_core::foldersize::folder_size;

#[test]
fn adds_every_file_below_and_stops_when_told() {
    let root = std::env::temp_dir().join(format!("sfe-foldersize-{}", std::process::id()));
    fs::create_dir_all(root.join("a/b")).unwrap();
    fs::write(root.join("one"), [0; 10]).unwrap();
    fs::write(root.join("a/two"), [0; 20]).unwrap();
    fs::write(root.join("a/b/three"), [0; 30]).unwrap();
    // Upward-pointing junction: following it would never terminate.
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(root.join("a").join("loop"))
        .arg(&root)
        .output()
        .unwrap();
    assert!(made.status.success());
    assert_eq!(folder_size(&root, || false), Some(60));
    assert_eq!(folder_size(&root, || true), None);
    fs::remove_dir(root.join("a").join("loop")).unwrap();
    fs::remove_dir_all(&root).unwrap();
}
