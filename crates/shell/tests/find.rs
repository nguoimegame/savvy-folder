use std::path::Path;
use std::time::Duration;

use sfe_shell::{FindRequest, aqs, find};

#[test]
fn finds_by_name_and_content_in_a_folder() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("bao-cao-zzq.txt"), "x").unwrap();
    std::fs::write(d.path().join("khac.txt"), "tu khoa qqzfind nam o day").unwrap();
    let exe = Path::new(env!("CARGO_BIN_EXE_sfe-shell-host"));
    let scope: Vec<u16> = d.path().to_string_lossy().encode_utf16().collect();
    for (query, expected) in [("zzq", "bao-cao-zzq.txt"), ("content:qqzfind", "khac.txt"), ("qqzfind", "khac.txt")] {
        let request = FindRequest { query: aqs(query), scope: Some(scope.clone()), limit: 50 };
        let (found, complete) = find(exe, &request, Duration::from_secs(60)).unwrap();
        let names: Vec<_> = found.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert!(complete, "{query}");
        assert_eq!(names, [expected], "{query}");
    }
}

#[test]
fn plain_words_search_names_and_content_but_aqs_passes_through() {
    assert_eq!(aqs("bao cao"), "(System.FileName:~=\"bao\" OR content:\"bao\") (System.FileName:~=\"cao\" OR content:\"cao\")");
    assert_eq!(aqs("author:an"), "author:an");
}
