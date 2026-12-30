//! Cleanup suggestions for a folder.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::attributes::{is_link, is_off_limits};
use crate::clock::unix_ms;
use crate::path::exact;
use crate::text::{fold, sort_key};

const DAY_MS: i64 = 86_400_000;
pub(crate) const INSTALLER_AGE_MS: i64 = 30 * DAY_MS;
const LOOSE_FILE_AGE_MS: i64 = 90 * DAY_MS;
const COMPARE_CHUNK: usize = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub path: PathBuf,
    pub action: Action,
    pub reason: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "folder", rename_all = "camelCase")]
pub enum Action {
    Delete,
    MoveTo(String),
}

struct Entry {
    name: OsString,
    is_dir: bool,
    size: u64,
    modified_ms: i64,
}

/// Scan direct children of `dir` and return cleanup suggestions.
/// Skips links (symlinks, junctions), hidden items, system items, and online-only files.
pub fn suggest(dir: &Path, now_ms: i64) -> io::Result<Vec<Suggestion>> {
    let mut entries = Vec::new();
    let mut files_by_name: HashMap<String, usize> = HashMap::new();

    for found in std::fs::read_dir(exact(dir))? {
        let Ok(found) = found else { continue };
        let Ok(meta) = found.metadata() else { continue };
        let attrs = meta.file_attributes();
        if is_link(&meta) || is_off_limits(attrs) {
            continue;
        }
        let is_dir = meta.is_dir();
        let name = found.file_name();
        let idx = entries.len();
        if !is_dir && let Some(text) = name.to_str() {
            files_by_name.insert(text.to_lowercase(), idx);
        }
        entries.push(Entry {
            name,
            is_dir,
            size: if is_dir { 0 } else { meta.file_size() },
            modified_ms: unix_ms(meta.last_write_time()),
        });
    }

    let mut ranked: Vec<(u8, Box<[u8]>, OsString, Suggestion)> = Vec::new();
    for (idx, entry) in entries.iter().enumerate() {
        let Some((action, reason)) = classify(dir, idx, entry, &entries, &files_by_name, now_ms) else {
            continue;
        };
        let wide: Vec<u16> = entry.name.encode_wide().collect();
        let rank = match action {
            Action::Delete => 0,
            Action::MoveTo(_) => 1,
        };
        let suggestion = Suggestion {
            path: dir.join(&entry.name),
            action,
            reason,
            size: entry.size,
        };
        ranked.push((rank, sort_key(&wide), entry.name.clone(), suggestion));
    }

    ranked.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
    Ok(ranked.into_iter().map(|(_, _, _, suggestion)| suggestion).collect())
}

/// Apply 4 rules in order; stop at the first match.
fn classify(
    dir: &Path,
    idx: usize,
    entry: &Entry,
    entries: &[Entry],
    files_by_name: &HashMap<String, usize>,
    now_ms: i64,
) -> Option<(Action, String)> {
    // Rule 1: duplicate copy with identical content to the original file in the same folder.
    if !entry.is_dir
        && let Some(orig) = find_duplicate_original(dir, idx, entry, entries, files_by_name)
    {
        let orig_name = orig.name.to_string_lossy();
        return Some((Action::Delete, format!("Bản sao trùng nội dung với \"{orig_name}\"")));
    }

    // Rule 2: installer older than 30 days.
    let ext = if entry.is_dir {
        None
    } else {
        Path::new(&entry.name).extension().and_then(|e| e.to_str())
    };
    let age_ms = now_ms.saturating_sub(entry.modified_ms);
    if !entry.is_dir
        && age_ms > INSTALLER_AGE_MS
        && is_installer(&entry.name.to_string_lossy(), false)
    {
        return Some((Action::Delete, "Bộ cài đã cũ hơn 30 ngày".into()));
    }

    // Rule 3: completely empty folder (contains no items).
    if entry.is_dir {
        return is_empty_dir(&dir.join(&entry.name))
            .then(|| (Action::Delete, "Thư mục trống".into()));
    }

    // Rule 4: loose files older than 90 days, grouped into subfolders by extension.
    if age_ms > LOOSE_FILE_AGE_MS
        && let Some(ext) = ext
        && let Some(folder) = category_folder(ext)
        && can_move_into(dir, folder, &entry.name)
    {
        return Some((
            Action::MoveTo(folder.into()),
            format!("File đã cũ hơn 90 ngày, nên gom vào thư mục \"{folder}\""),
        ));
    }

    None
}

fn find_duplicate_original<'a>(
    dir: &Path,
    idx: usize,
    entry: &Entry,
    entries: &'a [Entry],
    files_by_name: &HashMap<String, usize>,
) -> Option<&'a Entry> {
    let name = entry.name.to_str()?;
    let path = dir.join(&entry.name);
    for candidate in original_candidates(name) {
        let Some(&orig_idx) = files_by_name.get(&candidate.to_lowercase()) else {
            continue;
        };
        if orig_idx == idx {
            continue;
        }
        let orig = &entries[orig_idx];
        if orig.size != entry.size {
            continue;
        }
        if same_contents(&path, &dir.join(&orig.name)).unwrap_or(false) {
            return Some(orig);
        }
    }
    None
}

/// Split stem and extension (including the dot). Dotfiles like `.env` have no extension.
fn split_stem_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => (&name[..dot], &name[dot..]),
        _ => (name, ""),
    }
}

/// Strip an ASCII suffix (case-insensitive), returning it only if the remaining part is non-empty.
fn strip_suffix_ci<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    let start = s.len().checked_sub(suffix.len())?;
    (start > 0 && s.is_char_boundary(start) && s[start..].eq_ignore_ascii_case(suffix))
        .then(|| &s[..start])
}

/// Strip a numbered suffix of the form ` (123)` from the end of the stem.
fn strip_numbered_copy(stem: &str) -> Option<&str> {
    let inner = stem.strip_suffix(')')?;
    let (base, digits) = inner.rsplit_once(" (")?;
    (!base.is_empty() && !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then_some(base)
}

/// Candidate original filenames for a copy (`name (1).ext` or `name - Copy.ext`).
fn original_candidates(name: &str) -> Vec<String> {
    let (stem, ext) = split_stem_ext(name);
    let mut out = Vec::new();
    if let Some(base) = strip_numbered_copy(stem) {
        out.push(format!("{base}{ext}"));
        if let Some(root) = strip_suffix_ci(base, " - Copy") {
            out.push(format!("{root}{ext}"));
        }
    } else if let Some(base) = strip_suffix_ci(stem, " - Copy") {
        out.push(format!("{base}{ext}"));
    }
    out
}

/// Read until `buf` is full or EOF is reached.
fn read_chunk(file: &mut File, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match file.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

/// Compare two files' contents in small chunks without loading entire files into memory.
fn same_contents(a: &Path, b: &Path) -> io::Result<bool> {
    let mut fa = File::open(exact(a))?;
    let mut fb = File::open(exact(b))?;
    let mut ba = [0u8; COMPARE_CHUNK];
    let mut bb = [0u8; COMPARE_CHUNK];
    loop {
        let na = read_chunk(&mut fa, &mut ba)?;
        let nb = read_chunk(&mut fb, &mut bb)?;
        if na != nb || ba[..na] != bb[..nb] {
            return Ok(false);
        }
        if na == 0 {
            return Ok(true);
        }
    }
}

/// Whether a file is an installer. Many `.exe` files are standalone apps that would be lost if
/// deleted: only match if the name indicates an installer, or `installed` (matches an installed
/// program name) paired with a version number.
pub(crate) fn is_installer(name: &str, installed: bool) -> bool {
    let (stem, ext) = split_stem_ext(name);
    if ext.eq_ignore_ascii_case(".msi") || ext.eq_ignore_ascii_case(".msix") {
        return true;
    }
    let stem = fold(stem);
    if !ext.eq_ignore_ascii_case(".exe") || stem.contains("unins") {
        return false;
    }
    let version = |word: &str| word.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit());
    stem.contains("setup") || stem.contains("install") || (installed && stem.split(|c: char| !c.is_alphanumeric()).any(version))
}

/// Folder contains no items at all (including hidden files). Unreadable folders count as
/// non-empty.
fn is_empty_dir(path: &Path) -> bool {
    match std::fs::read_dir(exact(path)) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => false,
    }
}

fn category_folder(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" => Some("Ảnh"),
        "mp4" | "mkv" | "mov" | "avi" | "webm" => Some("Video"),
        "mp3" | "m4a" | "flac" | "wav" | "ogg" => Some("Nhạc"),
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv" => Some("Tài liệu"),
        "zip" | "rar" | "7z" | "gz" | "tar" | "iso" => Some("File nén"),
        _ => None,
    }
}

/// Only suggest moving when the destination folder has no name collision and is not a link or
/// regular file.
fn can_move_into(dir: &Path, folder: &str, name: &OsStr) -> bool {
    let dest_dir = dir.join(folder);
    match std::fs::symlink_metadata(exact(&dest_dir)) {
        Ok(meta) if is_link(&meta) || !meta.is_dir() => false,
        Ok(_) => matches!(
            std::fs::symlink_metadata(exact(&dest_dir.join(name))),
            Err(e) if e.kind() == io::ErrorKind::NotFound
        ),
        Err(e) if e.kind() == io::ErrorKind::NotFound => true,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tach_ten_file_goc_tu_ban_sao() {
        assert_eq!(original_candidates("bao cao (1).pdf"), vec!["bao cao.pdf"]);
        assert_eq!(original_candidates("bao cao (42).pdf"), vec!["bao cao.pdf"]);
        assert_eq!(original_candidates("anh - Copy.jpg"), vec!["anh.jpg"]);
        assert_eq!(original_candidates("anh - copy.jpg"), vec!["anh.jpg"]);
        assert_eq!(original_candidates("anh - Copy (2).jpg"), vec!["anh - Copy.jpg", "anh.jpg"]);
        assert_eq!(original_candidates("README (1)"), vec!["README"]);
        assert_eq!(original_candidates(".env (1)"), vec![".env"]);
        assert!(original_candidates(" (1).txt").is_empty());
        assert!(original_candidates(" - Copy.txt").is_empty());
        assert!(original_candidates("bao cao ().pdf").is_empty());
        assert!(original_candidates("bao cao (abc).pdf").is_empty());
        assert!(original_candidates("bao cao(1).pdf").is_empty());
    }

    #[test]
    fn phan_loai_duoi_file_theo_thu_muc() {
        for ext in ["jpg", "JPEG", "png", "gif", "webp", "bmp", "heic"] {
            assert_eq!(category_folder(ext), Some("Ảnh"), "{ext}");
        }
        for ext in ["mp4", "MKV", "mov", "avi", "webm"] {
            assert_eq!(category_folder(ext), Some("Video"), "{ext}");
        }
        for ext in ["mp3", "m4a", "FLAC", "wav", "ogg"] {
            assert_eq!(category_folder(ext), Some("Nhạc"), "{ext}");
        }
        for ext in ["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "md", "CSV"] {
            assert_eq!(category_folder(ext), Some("Tài liệu"), "{ext}");
        }
        for ext in ["zip", "rar", "7z", "gz", "tar", "ISO"] {
            assert_eq!(category_folder(ext), Some("File nén"), "{ext}");
        }
        assert_eq!(category_folder("exe"), None);
        assert_eq!(category_folder("log"), None);
    }
}
