//! File operation journal and undo logic.

use std::collections::hash_map::DefaultHasher;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Done, FileOp, MoveItem};
use crate::attributes::{ATTR_DIRECTORY, ATTR_REPARSE_POINT};
use crate::path::exact;

/// Fingerprint used to tell whether an item changed after an operation finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub dir: bool,
    pub size: u64,
    pub modified: u64,
    /// Folder: hash of all child items. File: 0.
    pub digest: u64,
}

/// Fingerprint of an item currently on disk. Links (junctions, symlinks) are not followed.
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
            // Subfolders: name only. Their mtime changes with inner items, which are already accounted for.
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

/// Fingerprint for rename and move. Reversing either loses nothing inside, so for folders we only
/// check it is still the same folder (creation time) without walking the entire tree.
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

/// Maximum number of undoable operations.
const KEPT: usize = 50;

/// Executed operations, newest last. Held in memory only.
#[derive(Default)]
pub struct Journal {
    /// An issued operation and what it actually did.
    entries: VecDeque<(Vec<FileOp>, Vec<Done>)>,
    /// Recently undone operation, waiting to be redone.
    redo: Vec<Vec<FileOp>>,
}

impl Journal {
    pub fn push(&mut self, done: Vec<Done>) {
        self.record(Vec::new(), done);
    }

    /// Record a newly issued user operation: invalidates pending redo entries.
    pub fn record(&mut self, ops: Vec<FileOp>, done: Vec<Done>) {
        if done.is_empty() {
            return;
        }
        self.redo.clear();
        self.replayed(ops, done);
    }

    /// Record a redone operation so it can be undone again.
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

/// Inverse operation for a journal entry, plus items that cannot be undone.
#[derive(Debug, Default)]
pub struct Undo {
    pub ops: Vec<FileOp>,
    pub skipped: u32,
    pub overwritten: u32,
    pub permanent: u32,
}

fn unchanged(path: &Path, then: Stamp) -> bool {
    stamp(path).is_ok_and(|now| now == then)
}

fn same_item(path: &Path, then: Stamp) -> bool {
    stamp_moved(path).is_ok_and(|now| now == then)
}

/// Original location: parent folder and name. `None` if the name is not valid Unicode.
fn home(from: &Path) -> Option<(PathBuf, String)> {
    Some((from.parent()?.into(), from.file_name()?.to_str()?.into()))
}

pub fn plan_undo(done: &[Done]) -> Undo {
    let mut undo = Undo::default();
    let (mut remove, mut moves) = (Vec::new(), Vec::new());
    for (i, entry) in done.iter().enumerate() {
        let path = entry.result();
        // Items inside a folder being reversed as a whole move along with that folder.
        let covered = done.iter().enumerate().any(|(j, other)| {
            let dir = other.result();
            i != j && !other.replaced() && path != dir && path.starts_with(dir)
        });
        if covered {
            continue;
        }
        if entry.replaced() {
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
