//! Chép file trên máy lên FTP bằng `curl.exe` của Windows.
//! Địa chỉ (kèm tài khoản nếu có) đi vào curl qua stdin, không lên dòng lệnh.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::error::{ErrorCode, SfeError};
use crate::path::exact;
use crate::process::background;

/// Một file cần gửi: đường dẫn trên máy và các phần tên dưới thư mục đích.
#[derive(Debug, PartialEq)]
pub struct Upload {
    pub from: PathBuf,
    pub to: Vec<String>,
}

/// Mọi file bên dưới các mục được chọn. `taken`: tên đã có ở đích (chữ thường), mục trùng được đặt
/// tên khác. Liên kết không được đi theo; thư mục rỗng không được tạo.
pub fn plan(items: &[PathBuf], mut taken: HashSet<String>) -> Result<Vec<Upload>, SfeError> {
    let mut out = Vec::new();
    for item in items {
        let Some(name) = item.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        let path = Path::new(&name);
        let (stem, ext) = match path.extension().filter(|_| !item.is_dir()) {
            Some(ext) => (path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), format!(".{}", ext.to_string_lossy())),
            None => (name.clone(), String::new()),
        };
        let mut free = name.clone();
        let mut n = 1;
        while !taken.insert(free.to_lowercase()) {
            n += 1;
            free = format!("{stem} ({n}){ext}");
        }
        let mut pending = vec![(item.clone(), vec![free])];
        while let Some((from, to)) = pending.pop() {
            let meta = std::fs::symlink_metadata(exact(&from)).map_err(|e| SfeError::from_io(&e))?;
            if crate::attributes::is_link(&meta) {
                continue;
            }
            if !meta.is_dir() {
                out.push(Upload { from, to });
                continue;
            }
            for entry in std::fs::read_dir(exact(&from)).map_err(|e| SfeError::from_io(&e))? {
                let entry = entry.map_err(|e| SfeError::from_io(&e))?;
                let mut inside = to.clone();
                inside.push(entry.file_name().to_string_lossy().into_owned());
                pending.push((from.join(entry.file_name()), inside));
            }
        }
    }
    out.sort_by(|a, b| a.to.cmp(&b.to));
    Ok(out)
}

/// Mã hóa một phần của đường dẫn URL.
fn encode(part: &str) -> String {
    part.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Một chuỗi trong file cấu hình của curl.
fn quoted(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r");
    format!("\"{escaped}\"")
}

fn curl(config: &str) -> Result<String, SfeError> {
    let windows = std::env::var_os("SystemRoot").ok_or_else(|| SfeError::new(ErrorCode::NotFound, "Không tìm thấy Windows."))?;
    let io = |e: std::io::Error| SfeError::from_io(&e);
    let mut child = background(Path::new(&windows).join(r"System32\curl.exe"))
        // `-q` phải đứng đầu: bỏ qua file cấu hình riêng của người dùng.
        .args(["-q", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(io)?;
    child.stdin.take().expect("đã mở stdin").write_all(config.as_bytes()).map_err(io)?;
    let done = child.wait_with_output().map_err(io)?;
    if !done.status.success() {
        let why = String::from_utf8_lossy(&done.stderr);
        let why = why.trim().trim_start_matches("curl: ");
        return Err(SfeError::new(ErrorCode::Io, format!("Máy chủ FTP báo lỗi: {why}")));
    }
    Ok(String::from_utf8_lossy(&done.stdout).into_owned())
}

const COMMON: &str = "silent\nshow-error\ngloboff\nconnect-timeout = 20\n";

/// Địa chỉ thư mục luôn kết thúc bằng `/`.
fn folder(url: &str) -> Result<String, SfeError> {
    if !url.to_ascii_lowercase().starts_with("ftp://") || url.len() <= 6 {
        return Err(SfeError::new(ErrorCode::Invalid, "Đây không phải địa chỉ FTP."));
    }
    Ok(format!("{}/", url.trim_end_matches('/')))
}

/// Chép các mục vào thư mục `url`, không ghi đè mục đang có. Trả về số file đã gửi.
/// `stopped` được hỏi trước mỗi file.
pub fn ftp(url: &str, items: &[PathBuf], stopped: impl Fn() -> bool) -> Result<u32, SfeError> {
    let url = folder(url)?;
    let listed = curl(&format!("{COMMON}list-only\nurl = {}\n", quoted(&url)))?;
    let taken = listed.lines().map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty()).collect();
    let mut sent = 0;
    for upload in plan(items, taken)? {
        if stopped() {
            return Err(SfeError::new(ErrorCode::Cancelled, "Đã hủy."));
        }
        let to = upload.to.iter().map(|p| encode(p)).collect::<Vec<_>>().join("/");
        let from = upload.from.to_string_lossy();
        curl(&format!("{COMMON}ftp-create-dirs\nupload-file = {}\nurl = {}\n", quoted(&from), quoted(&format!("{url}{to}"))))?;
        sent += 1;
    }
    Ok(sent)
}
