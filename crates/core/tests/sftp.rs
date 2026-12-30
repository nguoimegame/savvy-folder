use std::fs;
use std::path::Path;

use sfe_core::sftp::Client;

#[test]
fn lists_uploads_and_downloads_against_a_real_sftp_server() {
    // `sftp-server` ships with Git for Windows; skip if not installed.
    let server = r"C:\PROGRA~1\Git\usr\lib\ssh\sftp-server.exe";
    if !Path::new(server).is_file() {
        return;
    }
    let client = Client { server: Some(server.replace('\\', "/")) };
    let here = tempfile::tempdir().unwrap();
    // This server is from MSYS: drive paths use `/c/...`.
    let remote = tempfile::tempdir().unwrap();
    let path = remote.path().to_string_lossy().replace('\\', "/");
    let url = format!("sftp://may/{}{}", path[..1].to_lowercase(), &path[2..]);
    fs::write(remote.path().join("a.txt"), "cũ").unwrap();
    fs::create_dir(here.path().join("Thư mục")).unwrap();
    fs::write(here.path().join("Thư mục").join("b [1].txt"), "trong").unwrap();
    fs::write(here.path().join("a.txt"), "mới").unwrap();

    assert_eq!(client.upload(&url, &[here.path().join("a.txt"), here.path().join("Thư mục")]).unwrap(), 2);
    let listed = client.list(&url).unwrap();
    let mut names: Vec<(&str, bool)> = listed.iter().map(|e| (e.name.as_str(), e.folder)).collect();
    names.sort();
    assert_eq!(names, [("Thư mục", true), ("a (2).txt", false), ("a.txt", false)]);

    let into = tempfile::tempdir().unwrap();
    fs::write(into.path().join("a.txt"), "đang có").unwrap();
    let urls: Vec<String> = listed.iter().filter(|e| e.name != "a (2).txt").map(|e| e.url.clone()).collect();
    assert_eq!(client.download(&urls, into.path()).unwrap(), 2);
    assert_eq!(fs::read_to_string(into.path().join("a.txt")).unwrap(), "đang có");
    assert_eq!(fs::read_to_string(into.path().join("a (2).txt")).unwrap(), "cũ");
    assert_eq!(fs::read_to_string(into.path().join("Thư mục").join("b [1].txt")).unwrap(), "trong");
}
