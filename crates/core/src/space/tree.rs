//! Size tree: all nodes share one array and UTF-16 names share one buffer, keeping one million
//! files under roughly 120 MB.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::listing::Kind;
use crate::text::extension;
use crate::win::same_name_ignoring_case;

pub(crate) const ROOT: u32 = 0;
/// No node: parent of the root, or end of a child list.
pub(crate) const NONE: u32 = u32::MAX;

pub(crate) const DIR: u8 = 1;
/// Folder could not be read, or was read incompletely.
pub(crate) const UNREADABLE: u8 = 2;
/// Removed from the tree. Kept in the array so `id` is never reused, but no longer looked up.
const REMOVED: u8 = 4;
pub(crate) const HIDDEN: u8 = 8;
/// Junction or symlink: present in the tree for search, but neither traversed nor counted.
pub(crate) const LINK: u8 = 16;
/// Online-only file: takes no space on disk.
pub(crate) const CLOUD: u8 = 32;
/// Flags read from disk alongside the name.
pub(crate) const ATTRIBUTES: u8 = HIDDEN | LINK | CLOUD;

/// A folder or file. `id` is its array index: stable, and children always have higher IDs than
/// parents, so iterating backward visits children before parents.
pub(crate) struct Node {
    pub(crate) parent: u32,
    pub(crate) first_child: u32,
    pub(crate) next_sibling: u32,
    name_start: u32,
    name_len: u16,
    pub(crate) flags: u8,
    /// File count across the entire subtree; a file counts itself.
    pub(crate) files: u32,
    pub(crate) size: u64,
    /// Modification time of this item itself, not aggregated.
    pub(crate) modified_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceRow {
    pub id: u32,
    pub name: String,
    pub ext: String,
    pub kind: Kind,
    pub size: u64,
    pub files: u64,
    pub modified_ms: i64,
    pub unreadable: bool,
}

/// Space taken by every file with the same extension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExtTotal {
    /// Lowercase, without the dot; empty for files without one.
    pub ext: String,
    pub size: u64,
    pub files: u64,
}

/// Extension of a UTF-16 name, cut the same way as `Path::extension`.
fn wide_extension(name: &[u16]) -> &[u16] {
    match name.iter().rposition(|&c| c == u16::from(b'.')) {
        Some(at) if at > 0 => &name[at + 1..],
        _ => &[],
    }
}

pub(crate) struct Tree {
    nodes: Vec<Node>,
    names: Vec<u16>,
    removed: usize,
    /// Logical length of `CLOUD` files; stored as 0 in the node. Kept separate since few exist.
    cloud_sizes: HashMap<u32, u64>,
    /// Number of unreadable or incompletely read folders still in the tree.
    unreadable: u32,
}

impl Tree {
    /// Tree containing only the root folder.
    pub(crate) fn new(root_name: &[u16]) -> Self {
        let mut tree = Self {
            nodes: Vec::new(),
            names: Vec::new(),
            removed: 0,
            cloud_sizes: HashMap::new(),
            unreadable: 0,
        };
        tree.push(NONE, root_name, DIR, 0);
        tree
    }

    fn push(&mut self, parent: u32, name: &[u16], flags: u8, modified_ms: i64) -> u32 {
        let id = self.nodes.len() as u32;
        let name_start = self.names.len() as u32;
        self.names.extend_from_slice(name);
        self.nodes.push(Node {
            parent,
            first_child: NONE,
            next_sibling: NONE,
            name_start,
            name_len: name.len() as u16,
            flags,
            files: 0,
            size: 0,
            modified_ms,
        });
        id
    }

    /// Prepends a child to `parent`. Files add `size` to themselves and all ancestors; links do not,
    /// and `CLOUD` files only increment the file count.
    pub(crate) fn add(&mut self, parent: u32, name: &[u16], flags: u8, size: u64, modified_ms: i64) -> u32 {
        let id = self.push(parent, name, flags, modified_ms);
        self.nodes[id as usize].next_sibling = self.nodes[parent as usize].first_child;
        self.nodes[parent as usize].first_child = id;
        if flags & (DIR | LINK) == 0 {
            let size = self.space_taken(id, flags, size);
            let mut at = id;
            while at != NONE {
                let node = &mut self.nodes[at as usize];
                node.size += size;
                node.files += 1;
                at = node.parent;
            }
        }
        id
    }

    /// Space this file occupies on disk; records the logical length if it is online-only.
    fn space_taken(&mut self, id: u32, flags: u8, size: u64) -> u64 {
        if flags & CLOUD == 0 {
            self.cloud_sizes.remove(&id);
            return size;
        }
        self.cloud_sizes.insert(id, size);
        0
    }

    /// Reserves space for this many nodes and name code units. Requests only a small margin because
    /// memory is shrunk after scanning and `Vec` growth doubles capacity.
    pub(crate) fn reserve(&mut self, nodes: usize, units: usize) {
        fn grow<T>(vec: &mut Vec<T>, more: usize) {
            if vec.capacity() - vec.len() < more {
                vec.reserve_exact(more + vec.len() / 16 + 256);
            }
        }
        grow(&mut self.nodes, nodes);
        grow(&mut self.names, units);
    }

    /// Writes newly read `ATTRIBUTES` flags, and for files also the length.
    pub(crate) fn update(&mut self, id: u32, attributes: u8, size: u64) {
        let flags = &mut self.nodes[id as usize].flags;
        *flags = *flags & !ATTRIBUTES | attributes;
        if *flags & (DIR | LINK) == 0 {
            let size = self.space_taken(id, attributes, size);
            self.resize(id, size);
        }
    }

    /// Updates a file's size and adjusts totals on all ancestors.
    fn resize(&mut self, id: u32, size: u64) {
        let old = self.nodes[id as usize].size;
        let mut at = id;
        while at != NONE {
            let node = &mut self.nodes[at as usize];
            node.size = node.size - old + size;
            at = node.parent;
        }
    }

    /// Removes these children of `parent` and everything beneath them, subtracting them from all
    /// ancestors.
    pub(crate) fn remove(&mut self, parent: u32, gone: &HashSet<u32>) {
        if gone.is_empty() {
            return;
        }
        let kept: Vec<u32> = self.all_children(parent).filter(|id| !gone.contains(id)).collect();
        let mut next = NONE;
        for &id in kept.iter().rev() {
            self.nodes[id as usize].next_sibling = next;
            next = id;
        }
        self.nodes[parent as usize].first_child = next;

        let (size, files) = gone.iter().fold((0, 0), |(size, files), &id| {
            let node = &self.nodes[id as usize];
            (size + node.size, files + node.files)
        });
        let mut at = parent;
        while at != NONE {
            let node = &mut self.nodes[at as usize];
            node.size -= size;
            node.files -= files;
            at = node.parent;
        }
        self.discard(gone.iter().copied().collect());
    }

    /// Removes the entire tree, including the root.
    pub(crate) fn clear(&mut self) {
        self.discard(vec![ROOT]);
        let root = &mut self.nodes[ROOT as usize];
        (root.size, root.files) = (0, 0);
    }

    /// Marks these nodes and all nodes beneath them as removed.
    fn discard(&mut self, mut stack: Vec<u32>) {
        while let Some(id) = stack.pop() {
            stack.extend(self.all_children(id));
            self.cloud_sizes.remove(&id);
            let node = &mut self.nodes[id as usize];
            self.unreadable -= u32::from(node.flags & UNREADABLE != 0);
            node.flags |= REMOVED;
            self.removed += 1;
        }
    }

    /// Number of removed nodes still occupying memory.
    pub(crate) fn removed(&self) -> usize {
        self.removed
    }

    /// This node, or the nearest ancestor still in the tree if it was removed.
    pub(crate) fn living(&self, id: u32) -> Option<u32> {
        let mut at = id;
        while self.nodes.get(at as usize)?.flags & REMOVED != 0 {
            at = self.nodes[at as usize].parent;
        }
        Some(at)
    }

    /// Total size and file count of the entire tree.
    pub(crate) fn totals(&self) -> (u64, u32) {
        let root = &self.nodes[ROOT as usize];
        (root.size, root.files)
    }

    pub(crate) fn unreadable(&self) -> u32 {
        self.unreadable
    }

    /// Records whether this folder is readable; returns `true` if the state changed.
    pub(crate) fn set_unreadable(&mut self, id: u32, on: bool) -> bool {
        let flags = &mut self.nodes[id as usize].flags;
        if (*flags & UNREADABLE != 0) == on {
            return false;
        }
        *flags ^= UNREADABLE;
        if on {
            self.unreadable += 1;
        } else {
            self.unreadable -= 1;
        }
        true
    }

    pub(crate) fn set_modified(&mut self, id: u32, modified_ms: i64) {
        self.nodes[id as usize].modified_ms = modified_ms;
    }

    /// Node count, including the root and removed nodes; every `id` is smaller than this.
    pub(crate) fn len(&self) -> usize {
        self.nodes.len()
    }

    #[cfg(test)]
    pub(crate) fn capacity_bytes(&self) -> usize {
        self.nodes.capacity() * size_of::<Node>() + self.names.capacity() * 2 + self.cloud_sizes.capacity() * 24
    }

    /// `None` if the node does not exist or was removed.
    pub(crate) fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.get(id as usize).filter(|n| n.flags & REMOVED == 0)
    }

    /// Name of an existing node.
    pub(crate) fn name(&self, id: u32) -> &[u16] {
        let node = &self.nodes[id as usize];
        &self.names[node.name_start as usize..][..node.name_len as usize]
    }

    /// An existing node, even if removed.
    pub(crate) fn any_node(&self, id: u32) -> &Node {
        &self.nodes[id as usize]
    }

    /// Parent of an existing node, even if removed.
    pub(crate) fn parent(&self, id: u32) -> u32 {
        self.nodes[id as usize].parent
    }

    /// Whether this existing node is a folder, even if removed.
    pub(crate) fn is_folder(&self, id: u32) -> bool {
        self.nodes[id as usize].flags & DIR != 0
    }

    /// Children counted toward size, i.e., excluding links.
    pub(crate) fn children(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        self.all_children(id).filter(|&at| self.nodes[at as usize].flags & LINK == 0)
    }

    /// All children, including links.
    pub(crate) fn all_children(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        let first = self.node(id).map_or(NONE, |n| n.first_child);
        std::iter::successors((first != NONE).then_some(first), |&at| {
            let next = self.nodes[at as usize].next_sibling;
            (next != NONE).then_some(next)
        })
    }

    /// Logical length of the file, including online-only files.
    pub(crate) fn full_size(&self, id: u32) -> u64 {
        let node = &self.nodes[id as usize];
        if node.flags & CLOUD == 0 { node.size } else { self.cloud_sizes.get(&id).copied().unwrap_or(0) }
    }

    /// Child with this name, case-insensitive. Prefers an exact match because a case-sensitive
    /// folder may contain both "a" and "A".
    pub(crate) fn child(&self, parent: u32, name: &[u16]) -> Option<u32> {
        self.children(parent)
            .find(|&id| self.name(id) == name)
            .or_else(|| self.children(parent).find(|&id| same_name_ignoring_case(self.name(id), name)))
    }

    /// Sizes of the root and every folder of at least `least` bytes, keyed by path relative to root.
    pub(crate) fn folder_sizes(&self, least: u64) -> BTreeMap<String, u64> {
        let mut found = BTreeMap::from([(String::new(), self.nodes[ROOT as usize].size)]);
        let mut pending = vec![(ROOT, String::new())];
        while let Some((id, path)) = pending.pop() {
            // A subfolder cannot be larger than its parent, so prune any branch below the threshold.
            for child in self.children(id).filter(|&c| self.is_folder(c) && self.nodes[c as usize].size >= least) {
                // Names that cannot be represented as a string cannot be reopened from there: skip the branch.
                let Ok(name) = String::from_utf16(self.name(child)) else { continue };
                let below = if path.is_empty() { name } else { format!("{path}\\{name}") };
                found.insert(below.clone(), self.nodes[child as usize].size);
                pending.push((child, below));
            }
        }
        found
    }

    /// Totals per extension of every file beneath `id`, largest first.
    pub(crate) fn ext_totals(&self, id: u32) -> Vec<ExtTotal> {
        let mut found: HashMap<String, (u64, u64)> = HashMap::new();
        // Most files share a few spellings, so only build a string for each new one.
        let mut spelled: HashMap<&[u16], (u64, u64)> = HashMap::new();
        let mut pending = vec![id];
        while let Some(at) = pending.pop() {
            for child in self.children(at) {
                if self.is_folder(child) {
                    pending.push(child);
                    continue;
                }
                let total = spelled.entry(wide_extension(self.name(child))).or_default();
                total.0 += self.nodes[child as usize].size;
                total.1 += 1;
            }
        }
        for (ext, (size, files)) in spelled {
            let total = found.entry(String::from_utf16_lossy(ext).to_lowercase()).or_default();
            total.0 += size;
            total.1 += files;
        }
        let mut totals: Vec<ExtTotal> = found.into_iter().map(|(ext, (size, files))| ExtTotal { ext, size, files }).collect();
        totals.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.ext.cmp(&b.ext)));
        totals
    }

    pub(crate) fn row(&self, id: u32) -> Option<SpaceRow> {
        let node = self.node(id)?;
        let name = OsString::from_wide(self.name(id));
        let kind = if node.flags & DIR != 0 { Kind::Folder } else { Kind::File };
        let ext = match kind {
            Kind::File => extension(&name),
            Kind::Folder => String::new(),
        };
        Some(SpaceRow {
            id,
            name: name.to_string_lossy().into_owned(),
            ext,
            kind,
            size: node.size,
            files: u64::from(node.files),
            modified_ms: node.modified_ms,
            unreadable: node.flags & UNREADABLE != 0,
        })
    }

    /// Path of the node, joined from the root path. Without `\\?\`.
    pub(crate) fn path(&self, root: &Path, id: u32) -> Option<PathBuf> {
        self.node(id)?;
        let mut chain = Vec::new();
        let mut at = id;
        while at != ROOT {
            chain.push(at);
            at = self.nodes[at as usize].parent;
        }
        let mut wide: Vec<u16> = root.as_os_str().encode_wide().collect();
        for &at in chain.iter().rev() {
            if wide.last() != Some(&u16::from(b'\\')) {
                wide.push(u16::from(b'\\'));
            }
            wide.extend_from_slice(self.name(at));
        }
        Some(OsString::from_wide(&wide).into())
    }

    /// Releases excess memory after scanning finishes.
    pub(crate) fn shrink(&mut self) {
        self.nodes.shrink_to_fit();
        self.names.shrink_to_fit();
    }
}

#[cfg(test)]
impl Tree {
    /// Allocated capacity not currently used.
    pub(crate) fn spare(&self) -> usize {
        self.nodes.capacity() - self.nodes.len() + self.names.capacity() - self.names.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_are_totalled_below_a_folder_only() {
        let mut tree = Tree::new(&wide("r"));
        let a = tree.add(ROOT, &wide("a.mp4"), DIR, 0, 0);
        let b = tree.add(a, &wide("b"), DIR, 0, 0);
        for (parent, name, size) in [(ROOT, "x.iso", 999), (a, "1.MP4", 5), (b, "2.mp4", 6), (b, ".gitignore", 1), (b, "tên.", 2), (a, "ảnh.JPG", 20)] {
            tree.add(parent, &wide(name), 0, size, 0);
        }
        tree.add(b, &wide("l.mp4"), LINK, 7, 0);
        let gone = tree.add(b, &wide("3.zip"), 0, 50, 0);
        tree.remove(b, &HashSet::from([gone]));
        let totals: Vec<_> = tree.ext_totals(a).into_iter().map(|t| (t.ext, t.size, t.files)).collect();
        assert_eq!(totals, [("jpg".into(), 20, 1), ("mp4".into(), 11, 2), (String::new(), 3, 2)]);
        for name in ["a.b.c", ".a", "a.", "a", "..", ".a.b"] {
            assert_eq!(String::from_utf16_lossy(wide_extension(&wide(name))), extension(name), "{name}");
        }
    }

    #[test]
    fn nodes_stay_small() {
        assert!(size_of::<Node>() <= 40, "{}", size_of::<Node>());
    }

    fn wide(name: &str) -> Vec<u16> {
        name.encode_utf16().collect()
    }

    #[test]
    fn removing_subtracts_from_every_level_and_retires_ids() {
        let mut tree = Tree::new(&wide("r"));
        let a = tree.add(ROOT, &wide("a"), DIR, 0, 0);
        let first = tree.add(a, &wide("1"), 0, 1, 0);
        let b = tree.add(a, &wide("b"), DIR, 0, 0);
        assert!(tree.set_unreadable(b, true) && !tree.set_unreadable(b, true));
        let inner = tree.add(b, &wide("2"), 0, 10, 0);
        let last = tree.add(a, &wide("3"), 0, 100, 0);
        assert_eq!(tree.totals(), (111, 3));

        assert_eq!(tree.unreadable(), 1);
        tree.remove(a, &HashSet::from([b, last]));
        assert_eq!(tree.unreadable(), 0);
        assert_eq!(tree.totals(), (1, 1));
        assert_eq!(tree.children(a).collect::<Vec<_>>(), [first]);
        assert_eq!(tree.removed(), 3);
        for id in [b, inner, last] {
            assert!(tree.row(id).is_none() && tree.path(Path::new("C:"), id).is_none());
            assert_eq!(tree.living(id), Some(a));
        }
        assert_eq!(tree.add(a, &wide("b"), 0, 5, 0), last + 1);

        tree.update(first, 0, 50);
        assert_eq!(tree.totals(), (55, 2));
        tree.clear();
        assert!(tree.node(ROOT).is_none() && tree.node(first).is_none());
        assert_eq!((tree.totals(), tree.living(first)), ((0, 0), None));
    }

    #[test]
    fn links_are_listed_apart_and_cloud_files_take_no_space() {
        let mut tree = Tree::new(&wide("r"));
        let file = tree.add(ROOT, &wide("a"), 0, 1, 0);
        let link = tree.add(ROOT, &wide("l"), DIR | LINK, 0, 0);
        let symlink = tree.add(ROOT, &wide("s"), LINK, 9, 0);
        let cloud = tree.add(ROOT, &wide("c"), CLOUD, 500, 0);
        assert_eq!(tree.totals(), (1, 2));
        assert_eq!(tree.children(ROOT).collect::<Vec<_>>(), [cloud, file]);
        assert_eq!(tree.all_children(ROOT).collect::<Vec<_>>(), [cloud, symlink, link, file]);
        assert_eq!(tree.child(ROOT, &wide("l")), None);
        assert_eq!((tree.full_size(cloud), tree.row(cloud).unwrap().size), (500, 0));
        assert_eq!(tree.full_size(file), 1);

        tree.remove(ROOT, &HashSet::from([link, cloud]));
        assert_eq!(tree.all_children(ROOT).collect::<Vec<_>>(), [symlink, file]);
        assert_eq!((tree.totals(), tree.full_size(cloud)), ((1, 1), 0));
        tree.clear();
        assert!(tree.node(symlink).is_none());
    }

    #[test]
    fn growing_after_a_scan_does_not_double_the_memory() {
        let mut tree = Tree::new(&wide("r"));
        for _ in 0..10_000 {
            tree.add(ROOT, &wide("a"), 0, 1, 0);
        }
        tree.shrink();
        tree.reserve(1, 1);
        tree.add(ROOT, &wide("a"), 0, 1, 0);
        assert!(tree.spare() < 3_000, "{}", tree.spare());
    }
}
