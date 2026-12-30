//! Find duplicate files by content.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::attributes::{is_cloud_only, is_hidden_or_system, is_link};
use crate::clock::unix_ms;
use crate::path::exact;

/// Leading bytes hashed as a quick filter before reading the full file.
const PARTIAL_BYTES: usize = 64 * 1024;
/// Stop scanning past this file count and mark results incomplete.
const MAX_FILES: usize = 200_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DupFile {
    pub path: PathBuf,
    pub modified_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub size: u64,
    pub files: Vec<DupFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub groups: Vec<Group>,
    pub complete: bool,
}

enum PrefixHash {
    /// Hash of the first 64 KiB and a flag indicating whether EOF was reached.
    Hash([u8; 32], bool),
    Unreadable,
    Stopped,
}

enum FullHash {
    Hash([u8; 32]),
    Unreadable,
    Stopped,
}

/// Recursively scan under `root` for groups of files with identical content.
/// Skips links (symlinks, junctions), hidden items, system items (and their contents), online-only
/// files, and empty files. Unreadable files are silently skipped.
pub fn find(root: &Path, stop: &AtomicBool) -> Found {
    find_with_limit(root, stop, MAX_FILES)
}

fn find_with_limit(root: &Path, stop: &AtomicBool, max_files: usize) -> Found {
    if stop.load(Ordering::Relaxed) {
        return Found { groups: Vec::new(), complete: false };
    }

    let (by_size, complete) = collect_by_size(root, stop, max_files);
    compare(by_size, complete, stop)
}

/// Content-duplicate groups among `files` (with sizes); empty files are skipped.
pub fn among(files: impl IntoIterator<Item = (DupFile, u64)>) -> Vec<Group> {
    let mut by_size: HashMap<u64, Vec<DupFile>> = HashMap::new();
    for (file, size) in files.into_iter().filter(|f| f.1 > 0) {
        by_size.entry(size).or_default().push(file);
    }
    compare(by_size, true, &AtomicBool::new(false)).groups
}

fn compare(by_size: HashMap<u64, Vec<DupFile>>, mut complete: bool, stop: &AtomicBool) -> Found {
    if stop.load(Ordering::Relaxed) {
        return Found { groups: Vec::new(), complete: false };
    }

    let mut groups = Vec::new();
    let mut buf = vec![0u8; PARTIAL_BYTES];

    'sizes: for (size, candidates) in by_size {
        if candidates.len() < 2 {
            continue;
        }
        if stop.load(Ordering::Relaxed) {
            complete = false;
            break;
        }

        // Step 1: group by SHA-256 hash of the first 64 KiB.
        let mut by_prefix: HashMap<[u8; 32], (Vec<DupFile>, bool)> = HashMap::new();
        for file in candidates {
            match hash_prefix(&file.path, &mut buf, stop) {
                PrefixHash::Hash(digest, eof) => {
                    let entry = by_prefix.entry(digest).or_insert_with(|| (Vec::new(), true));
                    entry.0.push(file);
                    entry.1 &= eof;
                }
                PrefixHash::Unreadable => {}
                PrefixHash::Stopped => {
                    complete = false;
                    break 'sizes;
                }
            }
        }

        // Step 2: for groups matching the first 64 KiB, hash the full file unless already read in step 1.
        for (_, (mut matched, all_eof)) in by_prefix {
            if matched.len() < 2 {
                continue;
            }
            if all_eof {
                sort_files(&mut matched);
                groups.push(Group { size, files: matched });
                continue;
            }

            let mut by_full: HashMap<[u8; 32], Vec<DupFile>> = HashMap::new();
            for file in matched {
                match hash_full(&file.path, &mut buf, stop) {
                    FullHash::Hash(digest) => by_full.entry(digest).or_default().push(file),
                    FullHash::Unreadable => {}
                    FullHash::Stopped => {
                        complete = false;
                        break 'sizes;
                    }
                }
            }

            for (_, mut files) in by_full {
                if files.len() >= 2 {
                    sort_files(&mut files);
                    groups.push(Group { size, files });
                }
            }
        }
    }

    if stop.load(Ordering::Relaxed) {
        complete = false;
    }

    groups.sort_by(|a, b| {
        wasted_bytes(b)
            .cmp(&wasted_bytes(a))
            .then_with(|| b.size.cmp(&a.size))
            .then_with(|| first_path(a).cmp(&first_path(b)))
    });

    Found { groups, complete }
}

/// Recursively walk `root` and group non-empty files by size.
fn collect_by_size(root: &Path, stop: &AtomicBool, max_files: usize) -> (HashMap<u64, Vec<DupFile>>, bool) {
    let mut by_size: HashMap<u64, Vec<DupFile>> = HashMap::new();
    let mut pending = vec![root.to_path_buf()];
    let mut walked = 0usize;
    let mut complete = true;

    'walk: while let Some(dir) = pending.pop() {
        if stop.load(Ordering::Relaxed) {
            complete = false;
            break;
        }
        let Ok(entries) = std::fs::read_dir(exact(&dir)) else { continue };
        for entry in entries {
            if stop.load(Ordering::Relaxed) {
                complete = false;
                break 'walk;
            }
            let Ok(entry) = entry else { continue };
            let Ok(meta) = entry.metadata() else { continue };
            let attrs = meta.file_attributes();
            // Skip hidden or system folders along with everything beneath them.
            if is_link(&meta) || is_hidden_or_system(attrs) {
                continue;
            }
            let path = dir.join(entry.file_name());
            if meta.is_dir() {
                pending.push(path);
                continue;
            }
            if is_cloud_only(attrs) {
                continue;
            }
            walked += 1;
            if walked > max_files {
                complete = false;
                break 'walk;
            }
            let size = meta.file_size();
            if size == 0 {
                continue;
            }
            by_size.entry(size).or_default().push(DupFile {
                path,
                modified_ms: unix_ms(meta.last_write_time()),
            });
        }
    }

    (by_size, complete)
}

/// SHA-256 hash of up to the first `buf.len()` bytes of a file.
fn hash_prefix(path: &Path, buf: &mut [u8], stop: &AtomicBool) -> PrefixHash {
    if stop.load(Ordering::Relaxed) {
        return PrefixHash::Stopped;
    }
    let Ok(mut file) = File::open(exact(path)) else {
        return PrefixHash::Unreadable;
    };
    let mut filled = 0;
    let mut eof = false;
    while filled < buf.len() {
        if stop.load(Ordering::Relaxed) {
            return PrefixHash::Stopped;
        }
        match file.read(&mut buf[filled..]) {
            Ok(0) => {
                eof = true;
                break;
            }
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return PrefixHash::Unreadable,
        }
    }
    if filled == 0 {
        return PrefixHash::Unreadable;
    }
    let mut hasher = Sha256::new();
    hasher.update(&buf[..filled]);
    PrefixHash::Hash(finish(hasher), eof)
}

/// SHA-256 hash of an entire file in small chunks without loading it into memory.
fn hash_full(path: &Path, buf: &mut [u8], stop: &AtomicBool) -> FullHash {
    if stop.load(Ordering::Relaxed) {
        return FullHash::Stopped;
    }
    let Ok(mut file) = File::open(exact(path)) else {
        return FullHash::Unreadable;
    };
    let mut hasher = Sha256::new();
    let mut read_any = false;
    loop {
        if stop.load(Ordering::Relaxed) {
            return FullHash::Stopped;
        }
        match file.read(buf) {
            Ok(0) => {
                return if read_any {
                    FullHash::Hash(finish(hasher))
                } else {
                    FullHash::Unreadable
                };
            }
            Ok(n) => {
                read_any = true;
                hasher.update(&buf[..n]);
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return FullHash::Unreadable,
        }
    }
}

fn finish(hasher: Sha256) -> [u8; 32] {
    let mut out = [0u8; 32];
    out.copy_from_slice(&hasher.finalize()[..]);
    out
}

/// Within a group: oldest modified file first, ties broken by path.
fn sort_files(files: &mut [DupFile]) {
    files.sort_by(|a, b| a.modified_ms.cmp(&b.modified_ms).then_with(|| a.path.cmp(&b.path)));
}

/// Wasted space: `size * (n - 1)`.
fn wasted_bytes(group: &Group) -> u128 {
    u128::from(group.size) * group.files.len().saturating_sub(1) as u128
}

fn first_path(group: &Group) -> Option<&Path> {
    group.files.first().map(|f| f.path.as_path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vuot_gioi_han_so_file_thi_danh_dau_chua_day_du() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a1.txt"), b"nhom 1").unwrap();
        std::fs::write(d.path().join("a2.txt"), b"nhom 1").unwrap();
        std::fs::write(d.path().join("b1.txt"), b"nhom 222").unwrap();
        std::fs::write(d.path().join("b2.txt"), b"nhom 222").unwrap();

        let stop = AtomicBool::new(false);
        let du = find_with_limit(d.path(), &stop, 4);
        assert!(du.complete);
        assert_eq!(du.groups.len(), 2);

        let vuot = find_with_limit(d.path(), &stop, 3);
        assert!(!vuot.complete);
    }

    #[test]
    fn tinh_dung_luong_lang_phi_khong_tran_so() {
        let g = Group {
            size: u64::MAX,
            files: vec![
                DupFile { path: PathBuf::from("a"), modified_ms: 0 },
                DupFile { path: PathBuf::from("b"), modified_ms: 0 },
                DupFile { path: PathBuf::from("c"), modified_ms: 0 },
            ],
        };
        assert_eq!(wasted_bytes(&g), u128::from(u64::MAX) * 2);
    }
}
