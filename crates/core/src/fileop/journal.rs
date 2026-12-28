//! Nhật ký thao tác file và cách hoàn tác.

use std::collections::hash_map::DefaultHasher;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Done, FileOp, MoveItem};
use crate::path::exact;
use crate::win::{ATTR_DIRECTORY, ATTR_REPARSE_POINT};

/// Dấu để biết một mục có bị đổi từ lúc thao tác xong không.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub dir: bool,
    pub size: u64,
    pub modified: u64,
    /// Thư mục: băm mọi mục con. File: 0.
    pub digest: u64,
}

/// Dấu của một mục đang có trên đĩa. Liên kết (junction, symlink) không được đi theo.
pub fn stamp(path: &Path) -> std::io::Result<Stamp> {
    let root = exact(path);
    let meta = std::fs::symlink_metadata(&root)?;
    if !is_walked(meta.file_attributes()) {
        return Ok(Stamp { dir: false, size: meta.file_size(), modified: meta.last_write_time(), digest: 0 });
    }
    let mut found = Vec::new();
    let mut pending = vec![root.clone()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            let full = entry.path();
            let name: Vec<u16> = full.strip_prefix(&root).unwrap_or(&full).as_os_str().encode_wide().collect();
            // Thư mục con: chỉ tên. Giờ sửa của nó đổi theo các mục bên trong, mà các mục ấy đã được tính.
            if is_walked(meta.file_attributes()) {
                found.push((name, 0, 0));
                pending.push(full);
            } else {
                found.push((name, meta.file_size(), meta.last_write_time()));
            }
        }
    }
    found.sort_unstable();
    let mut hasher = DefaultHasher::new();
    found.hash(&mut hasher);
    Ok(Stamp { dir: true, size: 0, modified: 0, digest: hasher.finish() })
}

/// Dấu cho việc đổi tên và dời. Làm ngược hai việc này không mất gì bên trong, nên với thư mục chỉ
/// cần biết nó vẫn là thư mục ấy (giờ tạo), không cần đi hết cây.
pub fn stamp_moved(path: &Path) -> std::io::Result<Stamp> {
    let meta = std::fs::symlink_metadata(exact(path))?;
    if !is_walked(meta.file_attributes()) {
        return stamp(path);
    }
    Ok(Stamp { dir: true, size: 0, modified: meta.creation_time(), digest: 0 })
}

fn is_walked(attributes: u32) -> bool {
    attributes & ATTR_DIRECTORY != 0 && attributes & ATTR_REPARSE_POINT == 0
}

/// Số lệnh hoàn tác được.
const KEPT: usize = 50;

/// Các lệnh đã chạy, mới nhất ở cuối. Chỉ giữ trong bộ nhớ.
#[derive(Default)]
pub struct Journal {
    /// Lệnh đã ra và những gì nó làm được.
    entries: VecDeque<(Vec<FileOp>, Vec<Done>)>,
    /// Lệnh vừa hoàn tác, chờ làm lại.
    redo: Vec<Vec<FileOp>>,
}

impl Journal {
    pub fn push(&mut self, done: Vec<Done>) {
        self.record(Vec::new(), done);
    }

    /// Ghi một lệnh người dùng vừa ra: các lệnh chờ làm lại hết giá trị.
    pub fn record(&mut self, ops: Vec<FileOp>, done: Vec<Done>) {
        if done.is_empty() {
            return;
        }
        self.redo.clear();
        self.replayed(ops, done);
    }

    /// Ghi một lệnh được làm lại, để còn hoàn tác nó.
    pub fn replayed(&mut self, ops: Vec<FileOp>, done: Vec<Done>) {
        if done.is_empty() {
            return;
        }
        self.entries.push_back((ops, done));
        if self.entries.len() > KEPT {
            self.entries.pop_front();
        }
    }

    pub fn take(&mut self) -> Option<(Vec<FileOp>, Vec<Done>)> {
        self.entries.pop_back()
    }

    pub fn pop(&mut self) -> Option<Vec<Done>> {
        self.take().map(|(_, done)| done)
    }

    pub fn redo_push(&mut self, ops: Vec<FileOp>) {
        if !ops.is_empty() {
            self.redo.push(ops);
        }
    }

    pub fn redo_pop(&mut self) -> Option<Vec<FileOp>> {
        self.redo.pop()
    }
}

/// Lệnh ngược của một mục nhật ký, và những gì không làm lại được.
#[derive(Debug, Default)]
pub struct Undo {
    pub ops: Vec<FileOp>,
    pub skipped: u32,
    pub overwritten: u32,
    pub permanent: u32,
}

/// Chỗ một việc để lại kết quả (với Xóa: chỗ nó từng nằm).
fn result_of(done: &Done) -> (&Path, bool) {
    match done {
        Done::Renamed { to, .. } => (to, false),
        Done::Created { path, .. } => (path, false),
        Done::Copied { to, replaced, .. } | Done::Moved { to, replaced, .. } => (to, *replaced),
        Done::Deleted { from, .. } => (from, false),
    }
}

fn unchanged(path: &Path, then: Stamp) -> bool {
    stamp(path).is_ok_and(|now| now == then)
}

fn same_item(path: &Path, then: Stamp) -> bool {
    stamp_moved(path).is_ok_and(|now| now == then)
}

/// Chỗ cũ: thư mục cha và tên. `None` khi tên không viết được bằng Unicode.
fn home(from: &Path) -> Option<(PathBuf, String)> {
    Some((from.parent()?.into(), from.file_name()?.to_str()?.into()))
}

pub fn plan_undo(done: &[Done]) -> Undo {
    let mut undo = Undo::default();
    let (mut remove, mut moves) = (Vec::new(), Vec::new());
    for (i, entry) in done.iter().enumerate() {
        let (path, replaced) = result_of(entry);
        // Mục nằm trong một thư mục mà cả thư mục được làm lại thì đi theo thư mục ấy.
        let covered = done.iter().enumerate().any(|(j, other)| {
            let (dir, merged) = result_of(other);
            i != j && !merged && path != dir && path.starts_with(dir)
        });
        if covered {
            continue;
        }
        if replaced {
            undo.overwritten += 1;
            continue;
        }
        let mut back = |from: &Path, to: &Path| match home(to) {
            Some((to_dir, name)) => moves.push(MoveItem { from: from.into(), to_dir, name: Some(name) }),
            None => undo.skipped += 1,
        };
        match entry {
            Done::Renamed { from, to, stamp } => match home(from) {
                Some((_, name)) if same_item(to, *stamp) => undo.ops.push(FileOp::Rename { path: to.clone(), name }),
                _ => undo.skipped += 1,
            },
            Done::Created { path, stamp } | Done::Copied { to: path, stamp, .. } => {
                if unchanged(path, *stamp) {
                    remove.push(path.clone());
                } else {
                    undo.skipped += 1;
                }
            }
            Done::Moved { from, to, stamp, .. } => {
                if same_item(to, *stamp) {
                    back(to, from);
                } else {
                    undo.skipped += 1;
                }
            }
            Done::Deleted { from, bin: Some(bin) } => {
                if exact(bin).symlink_metadata().is_ok() {
                    back(bin, from);
                } else {
                    undo.skipped += 1;
                }
            }
            Done::Deleted { bin: None, .. } => undo.permanent += 1,
        }
    }
    if !remove.is_empty() {
        undo.ops.push(FileOp::Delete { paths: remove });
    }
    if !moves.is_empty() {
        undo.ops.push(FileOp::Move { items: moves });
    }
    undo
}
