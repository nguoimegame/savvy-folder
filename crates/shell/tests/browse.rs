use std::path::Path;
use std::time::Duration;

use sfe_shell::{BrowseRequest, browse};

#[test]
fn lists_and_copies_through_the_shell() {
    let d = tempfile::tempdir().unwrap();
    let (from, to) = (d.path().join("from"), d.path().join("to"));
    std::fs::create_dir_all(from.join("sub")).unwrap();
    std::fs::create_dir(&to).unwrap();
    std::fs::write(from.join("a.txt"), "x").unwrap();
    let exe = Path::new(env!("CARGO_BIN_EXE_sfe-shell-host"));
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let wait = Duration::from_secs(30);

    let mut found = browse(exe, &BrowseRequest::Folder(text(&from)), wait).unwrap();
    found.sort_by_key(|e| e.folder);
    assert_eq!(found.len(), 2);
    assert!(!found[0].folder && found[1].folder);

    let items = found.iter().map(|e| e.parsing.clone()).collect();
    // Không in ra mục nào nên chỉ cần không lỗi.
    browse(exe, &BrowseRequest::Copy { items, dest: text(&to), silent: true }, wait).unwrap();
    assert!(to.join("sub").is_dir());
    assert_eq!(std::fs::read_to_string(to.join("a.txt")).unwrap(), "x");
    assert!(browse(exe, &BrowseRequest::Folder(text(&d.path().join("không có"))), wait).is_err());
    assert!(!browse(exe, &BrowseRequest::Computer, wait).unwrap().is_empty());
}
