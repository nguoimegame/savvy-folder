//! So sánh hai thư mục.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as Atomic};

use serde::Serialize;

use crate::listing::is_cloud_only;
use crate::path::exact;
use crate::win::{ATTR_HIDDEN, is_link};

const ATTR_SYSTEM: u32 = 0x4;
/// Dung sai thời gian sửa đổi 2 giây theo đơn vị 100 ns của FILETIME (phù hợp FAT32).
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub rel: String,
    pub status: Status,
    pub is_folder: bool,
    pub left_size: Option<u64>,
    pub right_size: Option<u64>,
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
    /// Thời gian sửa đổi theo FILETIME (100 ns từ năm 1601).
    modified: u64,
}

/// So sánh hai thư mục `left` và `right`, đệ quy vào các thư mục con có mặt ở cả hai bên.
/// Bỏ qua liên kết (symlink, junction), mục ẩn, mục hệ thống, file chỉ có trên mây và thư mục con
/// không đọc được. Lỗi khi thư mục gốc không đọc được; `complete` là `false` khi bị dừng qua `stop`
/// hoặc duyệt quá 100.000 mục.
pub fn compare(left: &Path, right: &Path, stop: &AtomicBool) -> io::Result<Compared> {
    compare_with_limit(left, right, stop, MAX_ENTRIES)
}

fn compare_with_limit(
    left: &Path,
    right: &Path,
    stop: &AtomicBool,
    max_entries: usize,
) -> io::Result<Compared> {
    let left_root = std::fs::read_dir(exact(left))?;
    let right_root = std::fs::read_dir(exact(right))?;

    let mut walker = Walker::new(stop, max_entries);
    if !walker.stopped() && walker.compare_pair(left, right, "", left_root, right_root) {
        while let Some((left_dir, right_dir, prefix)) = walker.pending.pop() {
            if walker.stopped() {
                break;
            }
            // Thư mục con không đọc được thì bỏ qua.
            let (Ok(left_entries), Ok(right_entries)) = (
                std::fs::read_dir(exact(&left_dir)),
                std::fs::read_dir(exact(&right_dir)),
            ) else {
                continue;
            };
            if !walker.compare_pair(&left_dir, &right_dir, &prefix, left_entries, right_entries) {
                break;
            }
        }
    }

    walker.diffs.sort_by_cached_key(|d| d.rel.to_lowercase());
    Ok(Compared { diffs: walker.diffs, complete: walker.complete })
}

struct Walker<'a> {
    stop: &'a AtomicBool,
    max_entries: usize,
    visited: usize,
    diffs: Vec<Diff>,
    pending: Vec<(PathBuf, PathBuf, String)>,
    complete: bool,
}

impl<'a> Walker<'a> {
    fn new(stop: &'a AtomicBool, max_entries: usize) -> Self {
        Self {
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

    /// Đọc các mục hợp lệ của một bên vào bảng tra theo tên viết thường.
    /// Trả về `None` khi bị dừng hoặc vượt quá giới hạn số mục đã duyệt.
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
            if is_link(&meta) || should_skip_attrs(attrs) {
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
                None => {
                    self.diffs.push(Diff {
                        rel,
                        status: Status::OnlyLeft,
                        is_folder: left.is_dir,
                        left_size: (!left.is_dir).then_some(left.size),
                        right_size: None,
                    });
                }
                Some(right) => match (left.is_dir, right.is_dir) {
                    (true, true) => {
                        self.pending.push((
                            left_dir.join(&left.name),
                            right_dir.join(&right.name),
                            rel,
                        ));
                    }
                    (false, false) => {
                        if let Some(status) = compare_files(&left, &right) {
                            self.diffs.push(Diff {
                                rel,
                                status,
                                is_folder: false,
                                left_size: Some(left.size),
                                right_size: Some(right.size),
                            });
                        }
                    }
                    _ => {
                        self.diffs.push(Diff {
                            rel,
                            status: Status::Different,
                            is_folder: false,
                            left_size: (!left.is_dir).then_some(left.size),
                            right_size: (!right.is_dir).then_some(right.size),
                        });
                    }
                },
            }
        }

        for (_, right) in right_map {
            if self.stopped() {
                return false;
            }
            self.diffs.push(Diff {
                rel: join_rel(prefix, &right.name),
                status: Status::OnlyRight,
                is_folder: right.is_dir,
                left_size: None,
                right_size: (!right.is_dir).then_some(right.size),
            });
        }

        true
    }
}

/// Mục ẩn, mục hệ thống hoặc file chỉ có trên mây thì bỏ qua.
fn should_skip_attrs(attrs: u32) -> bool {
    attrs & (ATTR_HIDDEN | ATTR_SYSTEM) != 0 || is_cloud_only(attrs)
}

/// Nối đường dẫn tương đối bằng dấu `\`.
fn join_rel(prefix: &str, name: &OsStr) -> String {
    let name = name.to_string_lossy();
    if prefix.is_empty() {
        name.into_owned()
    } else {
        format!("{prefix}\\{name}")
    }
}

/// So sánh hai file cùng tên: giống nhau khi cùng dung lượng và giờ sửa chênh không quá 2 giây.
fn compare_files(left: &Entry, right: &Entry) -> Option<Status> {
    if left.modified.abs_diff(right.modified) <= TIME_TOLERANCE_100NS {
        (left.size != right.size).then_some(Status::Different)
    } else if left.modified > right.modified {
        Some(Status::NewerLeft)
    } else {
        Some(Status::NewerRight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_entry(size: u64, modified: u64) -> Entry {
        Entry { name: OsString::from("a.txt"), is_dir: false, size, modified }
    }

    #[test]
    fn bo_qua_thuoc_tinh_an_he_thong_va_tren_may() {
        assert!(!should_skip_attrs(0));
        assert!(should_skip_attrs(ATTR_HIDDEN));
        assert!(should_skip_attrs(ATTR_SYSTEM));
        assert!(should_skip_attrs(0x0040_0000));
    }

    #[test]
    fn so_sanh_file_theo_bien_2_giay() {
        let base = 130_000_000_000_000_000u64;
        assert_eq!(compare_files(&file_entry(10, base), &file_entry(10, base)), None);
        assert_eq!(
            compare_files(&file_entry(10, base), &file_entry(10, base + TIME_TOLERANCE_100NS)),
            None
        );
        assert_eq!(
            compare_files(&file_entry(10, base), &file_entry(20, base + TIME_TOLERANCE_100NS)),
            Some(Status::Different)
        );
        assert_eq!(
            compare_files(&file_entry(10, base + TIME_TOLERANCE_100NS + 1), &file_entry(10, base)),
            Some(Status::NewerLeft)
        );
        assert_eq!(
            compare_files(&file_entry(10, base), &file_entry(20, base + TIME_TOLERANCE_100NS + 1)),
            Some(Status::NewerRight)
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

        let vua_du = compare_with_limit(trai.path(), phai.path(), &stop, 4).unwrap();
        assert!(vua_du.complete);
        assert_eq!(vua_du.diffs.len(), 4);

        let vuot_qua = compare_with_limit(trai.path(), phai.path(), &stop, 3).unwrap();
        assert!(!vuot_qua.complete);
    }
}
