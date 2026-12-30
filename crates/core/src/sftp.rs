//! SFTP via Windows `sftp.exe`. Authenticates using SSH keys and the user's `~/.ssh/config`;
//! the app never prompts for or stores passwords. Address: `sftp://[user@]host[:port][/folder]`.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::error::{ErrorCode, SfeError};
use crate::fileop::{check_name, free_name};
use crate::process::background;

#[derive(Debug, PartialEq)]
struct Target {
    host: String,
    port: Option<u16>,
    /// Empty means the login directory.
    dir: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub url: String,
    pub folder: bool,
}

fn invalid(what: &str) -> SfeError {
    SfeError::new(ErrorCode::Invalid, what)
}

pub fn is_sftp(url: &str) -> bool {
    url.get(..7).is_some_and(|start| start.eq_ignore_ascii_case("sftp://"))
}

fn parse(url: &str) -> Result<Target, SfeError> {
    let bad = || invalid("Gõ địa chỉ dạng sftp://tên@máy/thư-mục");
    let rest = url.get(7..).filter(|_| is_sftp(url)).ok_or_else(bad)?;
    let (authority, dir) = rest.find('/').map_or((rest, ""), |at| (&rest[..at], &rest[at..]));
    let (authority, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, Some(port.parse().map_err(|_| bad())?)),
        None => (authority, None),
    };
    // A name starting with `-` would be parsed as an sftp option.
    let part = |s: &str| !s.is_empty() && !s.starts_with('-') && s.chars().all(|c| c.is_alphanumeric() || "._-".contains(c));
    let ok = match authority.split_once('@') {
        Some((user, host)) => part(user) && part(host),
        None => part(authority),
    };
    if !ok || dir.chars().any(char::is_control) {
        return Err(bad());
    }
    Ok(Target { host: authority.to_string(), port, dir: dir.trim_end_matches('/').to_string() })
}

/// A path in an sftp batch file. `glob`: remote path where wildcards are expanded.
fn quoted(path: &str, glob: bool) -> Result<String, SfeError> {
    if path.chars().any(char::is_control) {
        return Err(invalid("Tên có ký tự không gửi được qua SFTP."));
    }
    let special = if glob { "\\\"*?[]" } else { "\\\"" };
    let mut out = String::from("\"");
    for c in path.chars() {
        if special.contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    Ok(out)
}

/// Local path using `/` so `\` is not treated as an escape character.
fn local(path: &Path) -> Result<String, SfeError> {
    quoted(&path.to_string_lossy().replace('\\', "/"), false)
}

/// Option for tests to connect directly to a local `sftp-server`.
#[derive(Default)]
pub struct Client {
    pub server: Option<String>,
}

impl Client {
    fn run(&self, target: &Target, script: &str) -> Result<String, SfeError> {
        let windows = std::env::var_os("SystemRoot").ok_or_else(|| invalid("Không tìm thấy Windows."))?;
        let exe = Path::new(&windows).join(r"System32\OpenSSH\sftp.exe");
        if !exe.is_file() {
            return Err(SfeError::new(ErrorCode::Unsupported, "Máy chưa cài OpenSSH Client của Windows."));
        }
        let mut command = background(exe);
        // Batch mode never prompts for a password.
        command.args(["-q", "-b", "-", "-o", "ConnectTimeout=20"]);
        if let Some(port) = target.port {
            command.arg("-P").arg(port.to_string());
        }
        match &self.server {
            Some(server) => command.args(["-D", server]),
            None => command.arg("--").arg(&target.host),
        };
        let io = |e: std::io::Error| SfeError::from_io(&e);
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(io)?;
        // Close stdin after writing; if sftp exits before reading it all, the exit code explains why.
        let _ = child.stdin.take().expect("đã mở stdin").write_all(script.as_bytes());
        let done = child.wait_with_output().map_err(io)?;
        if !done.status.success() {
            let why = String::from_utf8_lossy(&done.stderr).trim().to_string();
            let hint = if why.contains("Permission denied (") {
                "Máy chủ không nhận khóa SSH. App không dùng mật khẩu: hãy thêm khóa công khai của bạn lên máy chủ.".into()
            } else if why.contains("Host key verification failed") {
                format!("Chưa biết máy chủ này. Mở Terminal chạy `ssh {}` một lần để xác nhận.", target.host)
            } else {
                format!("SFTP báo lỗi: {why}")
            };
            return Err(SfeError::new(ErrorCode::Io, hint));
        }
        Ok(String::from_utf8_lossy(&done.stdout).into_owned())
    }

    /// Items in a remote directory.
    pub fn list(&self, url: &str) -> Result<Vec<Entry>, SfeError> {
        let target = parse(url)?;
        let mut script = String::new();
        if !target.dir.is_empty() {
            script.push_str(&format!("cd {}\n", quoted(&target.dir, true)?));
        }
        script.push_str("ls -ln\n");
        let base = url.trim_end_matches('/');
        Ok(self.run(&target, &script)?.lines().filter_map(|line| entry(line, base)).collect())
    }

    /// Copies remote items into the `into` folder without overwriting.
    pub fn download(&self, urls: &[String], into: &Path) -> Result<u32, SfeError> {
        let mut taken = HashSet::new();
        let mut count = 0;
        for url in urls {
            let target = parse(url)?;
            let name = target.dir.rsplit('/').next().unwrap_or_default().to_string();
            check_name(&name)?;
            let path = Path::new(&name);
            let (stem, ext) = match path.extension() {
                Some(ext) => (path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), format!(".{}", ext.to_string_lossy())),
                None => (name.clone(), String::new()),
            };
            let mut free = free_name(into, &stem, &ext);
            let mut n = 1;
            while !taken.insert(free.to_lowercase()) {
                n += 1;
                free = format!("{stem} ({n}){ext}");
            }
            self.run(&target, &format!("get -R {} {}\n", quoted(&target.dir, true)?, local(&into.join(free))?))?;
            count += 1;
        }
        Ok(count)
    }

    /// Copies local items to the `url` folder; name collisions are renamed.
    pub fn upload(&self, url: &str, items: &[PathBuf]) -> Result<u32, SfeError> {
        let target = parse(url)?;
        let mut taken: HashSet<String> = self.list(url)?.into_iter().map(|e| e.name).collect();
        let mut script = String::new();
        let mut count = 0;
        for item in items {
            let Some(name) = item.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            let path = Path::new(&name);
            let (stem, ext) = match path.extension().filter(|_| !item.is_dir()) {
                Some(ext) => (path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), format!(".{}", ext.to_string_lossy())),
                None => (name.clone(), String::new()),
            };
            let mut free = name.clone();
            let mut n = 1;
            while !taken.insert(free.clone()) {
                n += 1;
                free = format!("{stem} ({n}){ext}");
            }
            let to = if target.dir.is_empty() { free } else { format!("{}/{free}", target.dir) };
            script.push_str(&format!("put -R {} {}\n", local(item)?, quoted(&to, false)?));
            count += 1;
        }
        if count > 0 {
            self.run(&target, &script)?;
        }
        Ok(count)
    }
}

/// One `ls -ln` line: permissions, link count, owner, group, size, month, day, time, then name.
fn entry(line: &str, base: &str) -> Option<Entry> {
    if !line.starts_with(['-', 'd', 'l']) {
        return None;
    }
    let mut rest = line;
    for _ in 0..8 {
        rest = rest.trim_start();
        rest = &rest[rest.find(char::is_whitespace)?..];
    }
    let name = rest.strip_prefix(' ').unwrap_or(rest);
    // Symlinks appear as `name -> target`.
    let name = if line.starts_with('l') { name.split(" -> ").next()? } else { name };
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return None;
    }
    Some(Entry { name: name.to_string(), url: format!("{base}/{name}"), folder: line.starts_with('d') })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_cannot_smuggle_options_or_commands() {
        assert_eq!(parse("sftp://an@may:2222/srv/a b/").unwrap(), Target { host: "an@may".into(), port: Some(2222), dir: "/srv/a b".into() });
        assert_eq!(parse("SFTP://may").unwrap().dir, "");
        for bad in ["sftp://-oProxyCommand=calc", "sftp://an@-x", "sftp://a b/", "sftp://may/a\nrm x", "ftp://may", "sftp://", "sftp://may:abc"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert_eq!(quoted(r#"a "*".txt"#, true).unwrap(), r#""a \"\*\".txt""#);
    }

    #[test]
    fn reads_long_listings() {
        let dir = entry("drwx------    ? 1001     513             0 Dec 29 02:19 thư mục  hai", "sftp://m/r").unwrap();
        assert_eq!((dir.name.as_str(), dir.folder, dir.url.as_str()), ("thư mục  hai", true, "sftp://m/r/thư mục  hai"));
        assert!(entry("sftp> ls -ln", "x").is_none());
        assert!(entry("drwxr-xr-x 2 0 0 4096 Jan  1  2020 ..", "x").is_none());
    }
}
