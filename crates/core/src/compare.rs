//! Compare two folders.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as Atomic};

use serde::Serialize;

use crate::attributes::{is_link, is_off_limits};
use crate::path::exact;

/// 2-second modification time tolerance in FILETIME 100 ns units (matches FAT32).
const TIME_TOLERANCE_100NS: u64 = 20_000_000;
const MAX_ENTRIES: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    OnlyLeft,
    OnlyRight,
    NewerLeft,
    NewerRight,
    Different,
    /// Same size and time, or same bytes when comparing contents; folders present on both sides.
    Same,
    /// A side could not be read, so nothing can be claimed about it.
    Unknown,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Also list items that are the same on both sides.
    pub same: bool,
    /// Compare the bytes of files of equal size instead of trusting the modification time.
    pub content: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub rel: String,
    pub status: Status,
    pub is_folder: bool,
    pub left_size: Option<u64>,
    pub right_size: Option<u64>,
    /// Modification time in Unix milliseconds; `None` for folders and missing items.
    pub left_modified_ms: Option<i64>,
    pub right_modified_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compared {
    pub diffs: Vec<Diff>,
    pub complete: bool,
}

struct Entry {
    name: OsString,
    is_dir: bool,
    size: u64,
    /// Modification time as FILETIME (100 ns since 1601).
    modified: u64,
}

/// Compare folders `left` and `right`, recursing into subfolders present on both sides.
/// Skips links (symlinks, junctions), hidden items, system items, and online-only files; unreadable
/// items are `Unknown`. Fails if a root folder is unreadable; `complete` is `false` if stopped
/// via `stop` or after visiting more than 100,000 items.
pub fn compare(left: &Path, right: &Path, options: Options, stop: &AtomicBool) -> io::Result<Compared> {
    compare_with_limit(left, right, options, stop, MAX_ENTRIES)
}

fn compare_with_limit(
    left: &Path,
    right: &Path,
    options: Options,
    stop: &AtomicBool,
    max_entries: usize,
) -> io::Result<Compared> {
    let left_root = std::fs::read_dir(exact(left))?;
    let right_root = std::fs::read_dir(exact(right))?;

    let mut walker = Walker::new(options, stop, max_entries);
    if !walker.stopped() && walker.compare_pair(left, right, "", left_root, right_root) {
        while let Some((left_dir, right_dir, prefix)) = walker.pending.pop() {
            if walker.stopped() {
                break;
            }
            let (Ok(left_entries), Ok(right_entries)) = (
                std::fs::read_dir(exact(&left_dir)),
                std::fs::read_dir(exact(&right_dir)),
            ) else {
                walker.diffs.push(Diff::folder(prefix, Status::Unknown));
                continue;
            };
            if options.same {
                walker.diffs.push(Diff::folder(prefix.clone(), Status::Same));
            }
            if !walker.compare_pair(&left_dir, &right_dir, &prefix, left_entries, right_entries) {
                break;
            }
        }
    }

    walker.diffs.sort_by_cached_key(|d| d.rel.to_lowercase());
    Ok(Compared { diffs: walker.diffs, complete: walker.complete })
}

impl Diff {
    fn new(rel: String, status: Status, left: Option<&Entry>, right: Option<&Entry>) -> Self {
        let size = |e: Option<&Entry>| e.filter(|e| !e.is_dir).map(|e| e.size);
        let time = |e: Option<&Entry>| e.filter(|e| !e.is_dir).map(|e| unix_ms(e.modified));
        Self {
            rel,
            status,
            is_folder: left.or(right).is_some_and(|e| e.is_dir) && left.zip(right).is_none(),
            left_size: size(left),
            right_size: size(right),
            left_modified_ms: time(left),
            right_modified_ms: time(right),
        }
    }

    /// Folder present on both sides.
    fn folder(rel: String, status: Status) -> Self {
        Self { is_folder: true, ..Self::new(rel, status, None, None) }
    }
}

struct Walker<'a> {
    options: Options,
    stop: &'a AtomicBool,
    max_entries: usize,
    visited: usize,
    diffs: Vec<Diff>,
    pending: Vec<(PathBuf, PathBuf, String)>,
    complete: bool,
}

impl<'a> Walker<'a> {
    fn new(options: Options, stop: &'a AtomicBool, max_entries: usize) -> Self {
        Self {
            options,
            stop,
            max_entries,
            visited: 0,
            diffs: Vec::new(),
            pending: Vec::new(),
            complete: true,
        }
    }

    fn stopped(&mut self) -> bool {
        if self.stop.load(Atomic::Relaxed) {
            self.complete = false;
            true
        } else {
            false
        }
    }

    /// Read valid items from one side into a map keyed by lowercase name.
    /// Returns `None` if stopped or the visited-item limit is exceeded.
    fn read_side(&mut self, entries: std::fs::ReadDir) -> Option<HashMap<String, Entry>> {
        let mut map = HashMap::new();
        for found in entries {
            if self.stopped() {
                return None;
            }
            let Ok(found) = found else { continue };
            self.visited += 1;
            if self.visited > self.max_entries {
                self.complete = false;
                return None;
            }
            let Ok(meta) = found.metadata() else { continue };
            let attrs = meta.file_attributes();
            if is_link(&meta) || is_off_limits(attrs) {
                continue;
            }
            let is_dir = meta.is_dir();
            let name = found.file_name();
            let key = name.to_string_lossy().to_lowercase();
            map.insert(
                key,
                Entry {
                    name,
                    is_dir,
                    size: if is_dir { 0 } else { meta.file_size() },
                    modified: meta.last_write_time(),
                },
            );
        }
        Some(map)
    }

    fn compare_pair(
        &mut self,
        left_dir: &Path,
        right_dir: &Path,
        prefix: &str,
        left_entries: std::fs::ReadDir,
        right_entries: std::fs::ReadDir,
    ) -> bool {
        let Some(left_map) = self.read_side(left_entries) else {
            return false;
        };
        let Some(mut right_map) = self.read_side(right_entries) else {
            return false;
        };

        for (key, left) in left_map {
            if self.stopped() {
                return false;
            }
            let rel = join_rel(prefix, &left.name);
            match right_map.remove(&key) {
                None => self.diffs.push(Diff::new(rel, Status::OnlyLeft, Some(&left), None)),
                Some(right) if left.is_dir && right.is_dir => {
                    self.pending.push((left_dir.join(&left.name), right_dir.join(&right.name), rel));
                }
                Some(right) if left.is_dir != right.is_dir => {
                    self.diffs.push(Diff::new(rel, Status::Different, Some(&left), Some(&right)));
                }
                Some(right) => {
                    let mut status = compare_files(&left, &right);
                    if self.options.content && left.size == right.size {
                        match same_bytes(&left_dir.join(&left.name), &right_dir.join(&right.name), self.stop) {
                            Ok(true) => status = Status::Same,
                            Ok(false) if status == Status::Same => status = Status::Different,
                            Ok(false) => {}
                            Err(_) if self.stopped() => return false,
                            Err(_) => status = Status::Unknown,
                        }
                    }
                    if status != Status::Same || self.options.same {
                        self.diffs.push(Diff::new(rel, status, Some(&left), Some(&right)));
                    }
                }
            }
        }

        for (_, right) in right_map {
            if self.stopped() {
                return false;
            }
            self.diffs.push(Diff::new(join_rel(prefix, &right.name), Status::OnlyRight, None, Some(&right)));
        }

        true
    }
}

/// Join relative paths with `\`.
fn join_rel(prefix: &str, name: &OsStr) -> String {
    let name = name.to_string_lossy();
    if prefix.is_empty() {
        name.into_owned()
    } else {
        format!("{prefix}\\{name}")
    }
}

/// FILETIME (100 ns since 1601) to Unix milliseconds.
fn unix_ms(filetime: u64) -> i64 {
    (filetime / 10_000) as i64 - 11_644_473_600_000
}

/// Compare two files with the same name: equal if same size and modification times differ by at
/// most 2 seconds.
fn compare_files(left: &Entry, right: &Entry) -> Status {
    if left.modified.abs_diff(right.modified) <= TIME_TOLERANCE_100NS {
        if left.size == right.size { Status::Same } else { Status::Different }
    } else if left.modified > right.modified {
        Status::NewerLeft
    } else {
        Status::NewerRight
    }
}

/// Whether two files hold the same bytes. Fails with `Interrupted` when `stop` is set midway.
fn same_bytes(left: &Path, right: &Path, stop: &AtomicBool) -> io::Result<bool> {
    const CHUNK: u64 = 1 << 20;
    let (mut left, mut right) = (File::open(exact(left))?, File::open(exact(right))?);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    loop {
        if stop.load(Atomic::Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        a.clear();
        b.clear();
        left.by_ref().take(CHUNK).read_to_end(&mut a)?;
        right.by_ref().take(CHUNK).read_to_end(&mut b)?;
        if a != b {
            return Ok(false);
        }
        if a.is_empty() {
            return Ok(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_entry(size: u64, modified: u64) -> Entry {
        Entry { name: OsString::from("a.txt"), is_dir: false, size, modified }
    }

    #[test]
    fn so_sanh_file_theo_bien_2_giay() {
        let base = 130_000_000_000_000_000u64;
        assert_eq!(compare_files(&file_entry(10, base), &file_entry(10, base)), Status::Same);
        assert_eq!(
            compare_files(&file_entry(10, base), &file_entry(10, base + TIME_TOLERANCE_100NS)),
            Status::Same
        );
        assert_eq!(
            compare_files(&file_entry(10, base), &file_entry(20, base + TIME_TOLERANCE_100NS)),
            Status::Different
        );
        assert_eq!(
            compare_files(&file_entry(10, base + TIME_TOLERANCE_100NS + 1), &file_entry(10, base)),
            Status::NewerLeft
        );
        assert_eq!(
            compare_files(&file_entry(10, base), &file_entry(20, base + TIME_TOLERANCE_100NS + 1)),
            Status::NewerRight
        );
    }

    #[test]
    fn dung_khi_vuot_qua_gioi_han_so_muc() {
        let trai = tempfile::tempdir().unwrap();
        let phai = tempfile::tempdir().unwrap();
        for i in 0..4 {
            std::fs::write(trai.path().join(format!("f{i}.txt")), b"a").unwrap();
        }
        let stop = AtomicBool::new(false);

        let vua_du = compare_with_limit(trai.path(), phai.path(), Options::default(), &stop, 4).unwrap();
        assert!(vua_du.complete);
        assert_eq!(vua_du.diffs.len(), 4);

        let vuot_qua = compare_with_limit(trai.path(), phai.path(), Options::default(), &stop, 3).unwrap();
        assert!(!vuot_qua.complete);
    }
}
