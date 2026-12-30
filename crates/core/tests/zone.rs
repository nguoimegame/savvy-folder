use sfe_core::zone::{Source, comes_from, parse, site, source_of};

#[test]
fn the_site_is_the_real_host() {
    assert_eq!(site("https://WWW.Example.com:8443/a?b#c").as_deref(), Some("example.com"));
    assert_eq!(site("https://ngan-hang.vn@ke-xau.net/x").as_deref(), Some("ke-xau.net"));
    assert_eq!(site("about:internet"), None);
    assert_eq!(site("file://server/x"), None);
}

#[test]
fn the_zone_stream_is_read_from_the_file() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("a.pdf");
    std::fs::write(&file, "x").unwrap();
    assert_eq!(source_of(&file), None);
    let stream = format!("{}:Zone.Identifier", file.display());
    std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://kho.vn/\r\nHostUrl=https://tai.kho.vn/a.pdf\r\n").unwrap();
    let found = source_of(&file).unwrap();
    assert_eq!(found, Source { url: "https://tai.kho.vn/a.pdf".into(), referrer: "https://kho.vn/".into() });
    for yes in ["kho.vn", "tai.kho.vn", "www.kho.vn", "https://kho.vn/x", "kho.vn/x", "kho.vn:443", "kho.vn."] {
        assert!(comes_from(&found, yes), "{yes}");
    }
    for no in ["ho.vn", "vn.kho", "", "  ", "www.", "https://"] {
        assert!(!comes_from(&found, no), "{no}");
    }
    assert_eq!(parse("[ZoneTransfer]\nZoneId=3\nHostUrl=about:internet"), None);
}

#[test]
fn a_long_path_still_has_its_stream_read() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("a".repeat(120));
    std::fs::create_dir(&dir).unwrap();
    // File path is shorter than MAX_PATH, but appending the stream name exceeds it.
    let file = dir.join("b".repeat(250 - dir.as_os_str().len() - 1));
    std::fs::write(&file, "x").unwrap();
    std::fs::write(format!("{}:Zone.Identifier", file.display()), "HostUrl=https://kho.vn/a").unwrap();
    assert!(source_of(&file).is_some());
}
