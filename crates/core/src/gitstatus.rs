//! Trạng thái Git của một thư mục.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;

use crate::path::plain;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Modified,
    Added,
    Untracked,
    Deleted,
    Renamed,
    Conflicted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStatus {
    pub branch: String,
    pub entries: BTreeMap<String, State>,
}

/// Phân tích đầu ra của `git status --porcelain=v1 -z --branch` cho thư mục có đường dẫn tương đối
/// `prefix` (đầu ra của `git rev-parse --show-prefix`, dùng dấu `/` và rỗng hoặc kết thúc bằng `/`).
pub fn parse(porcelain_z: &[u8], prefix: &str) -> GitStatus {
    let mut branch = String::new();
    let mut entries: BTreeMap<String, State> = BTreeMap::new();
    let mut records = porcelain_z.split(|&b| b == 0);

    while let Some(record) = records.next() {
        if record.is_empty() {
            continue;
        }
        if let Some(header) = record.strip_prefix(b"## ") {
            branch = parse_branch(&String::from_utf8_lossy(header));
            continue;
        }
        if record.len() < 4 || record[2] != b' ' {
            continue;
        }

        let (x, y) = (record[0], record[1]);
        // Đổi tên hoặc chép trong định dạng `-z` luôn kèm thêm một đường dẫn gốc kết thúc bằng NUL.
        if matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C') {
            let _ = records.next();
        }

        let Some(raw_state) = classify(x, y) else {
            continue;
        };

        let path = String::from_utf8_lossy(&record[3..]);
        let Some(rel) = strip_dir_prefix(&path, prefix) else {
            continue;
        };
        // Thư mục chưa được theo dõi kết thúc bằng `/`, cần bỏ đi để nhận đúng là mục con trực tiếp.
        let rel = rel.trim_end_matches('/');
        if rel.is_empty() {
            continue;
        }

        let (child, state) = match rel.split_once('/') {
            Some((folder, _)) => (
                folder,
                if raw_state == State::Conflicted { State::Conflicted } else { State::Modified },
            ),
            None => (rel, raw_state),
        };

        let key = child.to_lowercase();
        entries
            .entry(key)
            .and_modify(|current| *current = combine(*current, state))
            .or_insert(state);
    }

    GitStatus { branch, entries }
}

/// Đọc trạng thái Git của `dir`. Trả về `None` khi máy không có `git.exe` trong `PATH`
/// hoặc `dir` không nằm trong kho Git hợp lệ.
pub fn status(dir: &Path) -> Option<GitStatus> {
    let dir = plain(dir);
    let path_var = std::env::var_os("PATH")?;
    let git = find_git_in_path(&path_var, &dir)?;

    let prefix_bytes = run_git(&git, &dir, &["rev-parse", "--show-prefix"])?;
    let prefix = String::from_utf8_lossy(&prefix_bytes);
    let prefix = prefix.trim_end_matches(['\r', '\n']);

    let porcelain_z = run_git(
        &git,
        &dir,
        &["status", "--porcelain=v1", "-z", "--branch", "--", "."],
    )?;

    Some(parse(&porcelain_z, prefix))
}

/// Chạy một lệnh con của Git tại `dir`, ẩn cửa sổ console và tắt khóa tùy chọn, fsmonitor, hooks.
fn run_git(git: &Path, dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let output = Command::new(git)
        .current_dir(dir)
        .creation_flags(CREATE_NO_WINDOW)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(["-c", "core.fsmonitor=false", "-c", "core.hooksPath=NUL"])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then_some(output.stdout)
}

/// Tìm `git.exe` từ các mục đường dẫn tuyệt đối trong `PATH`, không bao giờ chạy file nằm trong `dir`.
fn find_git_in_path(path_var: &OsStr, dir: &Path) -> Option<PathBuf> {
    let dir_key = normalize_dir_key(dir);
    for entry in std::env::split_paths(path_var) {
        if !entry.is_absolute() {
            continue;
        }
        if !dir_key.is_empty() && normalize_dir_key(&entry) == dir_key {
            continue;
        }
        let candidate = entry.join("git.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn normalize_dir_key(path: &Path) -> String {
    let text = plain(path).to_string_lossy().replace('/', "\\");
    text.trim_end_matches('\\').to_lowercase()
}

/// Tách tên nhánh từ dòng tiêu đề `## ...`.
fn parse_branch(header: &str) -> String {
    let trimmed = header
        .strip_prefix("No commits yet on ")
        .or_else(|| header.strip_prefix("Initial commit on "))
        .unwrap_or(header);
    if trimmed.starts_with("HEAD (no branch)") {
        return "HEAD".to_owned();
    }
    let head = trimmed.split("...").next().unwrap_or(trimmed);
    head.split_whitespace().next().unwrap_or("").to_owned()
}

/// Đổi cặp mã trạng thái `XY` của Git sang `State`.
fn classify(x: u8, y: u8) -> Option<State> {
    match (x, y) {
        (b'U', _) | (_, b'U') | (b'A', b'A') | (b'D', b'D') => Some(State::Conflicted),
        (b'?', b'?') => Some(State::Untracked),
        (b'!', b'!') => None,
        (_, b'D') => Some(State::Deleted),
        (_, b'M' | b'T') => Some(State::Modified),
        (_, b'R') => Some(State::Renamed),
        (b'R', _) => Some(State::Renamed),
        (b'A' | b'C', _) => Some(State::Added),
        (b'D', _) => Some(State::Deleted),
        (b'M' | b'T', _) => Some(State::Modified),
        _ => None,
    }
}

/// Bỏ tiền tố thư mục `prefix` ở đầu `path`; trả về `None` nếu thay đổi nằm ngoài `prefix`.
fn strip_dir_prefix<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    let prefix = prefix.trim_end_matches(['\r', '\n']).trim_end_matches('/');
    if prefix.is_empty() {
        return Some(path);
    }
    if let Some(rest) = path.strip_prefix(prefix) {
        return rest.strip_prefix('/');
    }
    // Windows không phân biệt hoa thường tên thư mục.
    let mut rest = path;
    for want in prefix.split('/') {
        let (head, tail) = rest.split_once('/')?;
        if head != want && head.to_lowercase() != want.to_lowercase() {
            return None;
        }
        rest = tail;
    }
    Some(rest)
}

/// Gộp nhiều trạng thái cùng một mục con: `Conflicted` thắng `Modified`, `Modified` thắng các trạng thái còn lại.
fn combine(current: State, incoming: State) -> State {
    if priority(incoming) > priority(current) {
        incoming
    } else {
        current
    }
}

fn priority(state: State) -> u8 {
    match state {
        State::Conflicted => 2,
        State::Modified => 1,
        State::Added | State::Untracked | State::Deleted | State::Renamed => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bo_qua_duong_dan_tuong_doi_va_thu_muc_hien_tai_khi_tim_git() {
        let goc = tempfile::tempdir().unwrap();
        let thu_muc_xem = goc.path().join("kho");
        let thu_muc_git = goc.path().join("bin");
        let thu_muc_rong = goc.path().join("rong");
        std::fs::create_dir_all(&thu_muc_xem).unwrap();
        std::fs::create_dir_all(&thu_muc_git).unwrap();
        std::fs::create_dir_all(&thu_muc_rong).unwrap();

        // Đặt `git.exe` giả ngay trong thư mục đang xem và thư mục `git.exe` rỗng.
        std::fs::write(thu_muc_xem.join("git.exe"), b"gia").unwrap();
        std::fs::create_dir(thu_muc_rong.join("git.exe")).unwrap();
        let git_that = thu_muc_git.join("git.exe");
        std::fs::write(&git_that, b"that").unwrap();

        let path_var = std::env::join_paths([
            Path::new(""),
            Path::new("."),
            Path::new("bin"),
            Path::new(r"\bin"),
            thu_muc_xem.as_path(),
            thu_muc_rong.as_path(),
            thu_muc_git.as_path(),
        ])
        .unwrap();

        assert_eq!(find_git_in_path(&path_var, &thu_muc_xem), Some(git_that));
    }

    #[test]
    fn khong_tim_thay_git_khi_path_chi_co_muc_tuong_doi_hoac_trong() {
        let goc = tempfile::tempdir().unwrap();
        let path_var = std::env::join_paths([Path::new(""), Path::new("."), Path::new("khong_ton_tai")]).unwrap();
        assert_eq!(find_git_in_path(&path_var, goc.path()), None);
    }
}
