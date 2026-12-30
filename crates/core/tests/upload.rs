use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use sfe_core::upload::ftp;

type Stored = Arc<Mutex<HashMap<String, Vec<u8>>>>;

/// Minimal FTP server sufficient for curl: login, change dir, list names, and upload files.
fn serve(control: TcpStream, stored: Stored) {
    let mut out = control.try_clone().unwrap();
    let mut say = move |line: &str| out.write_all(format!("{line}\r\n").as_bytes()).unwrap();
    say("220 san sang");
    let mut cwd = Vec::new();
    let mut passive = None;
    for line in BufReader::new(control).lines() {
        let Ok(line) = line else { return };
        let (command, arg) = line.split_once(' ').unwrap_or((&line, ""));
        match command {
            "USER" => say("331 mat khau"),
            "PASS" => say("230 xong"),
            "PWD" => say("257 \"/\""),
            "CWD" => {
                if arg != "/" {
                    cwd.push(arg.to_string());
                }
                say("250 ok");
            }
            "MKD" => say("257 ok"),
            "TYPE" => say("200 ok"),
            "EPSV" => {
                let data = TcpListener::bind("127.0.0.1:0").unwrap();
                say(&format!("229 ok (|||{}|)", data.local_addr().unwrap().port()));
                passive = Some(data);
            }
            "NLST" => {
                let (mut data, _) = passive.take().unwrap().accept().unwrap();
                say("150 day");
                data.write_all(b"a.txt\r\n").unwrap();
                drop(data);
                say("226 xong");
            }
            "STOR" => {
                let (mut data, _) = passive.take().unwrap().accept().unwrap();
                say("150 gui di");
                let mut bytes = Vec::new();
                data.read_to_end(&mut bytes).unwrap();
                let path = cwd.iter().cloned().chain([arg.to_string()]).collect::<Vec<_>>().join("/");
                stored.lock().unwrap().insert(path, bytes);
                say("226 xong");
            }
            "QUIT" => return say("221 chao"),
            _ => say("502 khong ho tro"),
        }
    }
}

#[test]
fn uploads_files_and_folders_without_overwriting() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let stored = Stored::default();
    let keep = stored.clone();
    std::thread::spawn(move || {
        for client in server.incoming() {
            let keep = keep.clone();
            std::thread::spawn(move || serve(client.unwrap(), keep));
        }
    });

    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("a.txt"), "moi").unwrap();
    std::fs::create_dir(d.path().join("Thư mục")).unwrap();
    std::fs::write(d.path().join("Thư mục").join("b {1}.txt"), "trong").unwrap();
    let sent = ftp(&format!("ftp://127.0.0.1:{port}"), &[d.path().join("a.txt"), d.path().join("Thư mục")], || false).unwrap();

    assert_eq!(sent, 2);
    let stored = stored.lock().unwrap();
    // `a.txt` already exists on the server, so the uploaded file gets a different name.
    assert_eq!(stored["a (2).txt"], b"moi");
    assert_eq!(stored["Thư mục/b {1}.txt"], b"trong");
}

#[test]
fn refuses_what_is_not_ftp() {
    assert!(ftp("http://x/", &[], || false).is_err());
}
