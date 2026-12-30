use std::fs;

use sfe_core::recycle::read_bin;

#[test]
fn reads_info_files_and_skips_broken_ones() {
    let d = tempfile::tempdir().unwrap();
    let original: Vec<u16> = "C:\\Tài liệu\\báo cáo.txt".encode_utf16().chain([0]).collect();
    let mut info = Vec::new();
    // Version 2; 5 bytes; 2001-09-09T01:46:40Z.
    for n in [2u64, 5, 116_444_736_000_000_000 + 1_000_000_000 * 10_000_000] {
        info.extend(n.to_le_bytes());
    }
    info.extend((original.len() as u32).to_le_bytes());
    info.extend(original.iter().flat_map(|c| c.to_le_bytes()));
    fs::write(d.path().join("$IAB12.txt"), &info).unwrap();
    fs::write(d.path().join("$RAB12.txt"), "hello").unwrap();
    // Missing data file, and corrupted metadata file.
    fs::write(d.path().join("$IMISSING"), &info).unwrap();
    fs::write(d.path().join("$IBAD"), "x").unwrap();
    fs::write(d.path().join("$RBAD"), "x").unwrap();

    let items = read_bin(d.path());
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!((item.name.as_str(), item.from.as_str()), ("báo cáo.txt", "C:\\Tài liệu"));
    assert_eq!((item.size, item.deleted_ms, item.folder), (5, 1_000_000_000_000, false));
    assert!(item.id.ends_with("$RAB12.txt"));
}
