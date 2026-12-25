//! Cây dung lượng: mọi nút nằm chung một mảng, tên UTF-16 nằm chung một bộ đệm,
//! để một triệu file tốn dưới khoảng 120 MB.

use std::collections::HashSet;
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::listing::Kind;
use crate::win::same_name_ignoring_case;

pub(super) const ROOT: u32 = 0;
/// Không có nút: cha của gốc, hoặc hết danh sách con.
pub(super) const NONE: u32 = u32::MAX;

pub(super) const DIR: u8 = 1;
/// Thư mục đọc không được, hoặc đọc dở.
pub(super) const UNREADABLE: u8 = 2;
/// Đã gỡ khỏi cây. Nút vẫn nằm trong mảng để `id` không bị dùng lại, nhưng không tra ra nữa.
const REMOVED: u8 = 4;

/// Một thư mục hoặc file. `id` là vị trí trong mảng: không đổi, và con luôn lớn hơn cha,
/// nên duyệt từ cuối mảng là đi từ con lên cha.
pub(super) struct Node {
    pub(super) parent: u32,
    pub(super) first_child: u32,
    pub(super) next_sibling: u32,
    name_start: u32,
    name_len: u16,
    pub(super) flags: u8,
    /// Số file trong cả cây con; file tính chính nó.
    pub(super) files: u32,
    pub(super) size: u64,
    /// Ngày sửa của chính mục này, không cộng dồn.
    pub(super) modified_ms: i64,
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

pub(super) struct Tree {
    nodes: Vec<Node>,
    names: Vec<u16>,
    removed: usize,
    /// Số thư mục đọc không được, hoặc đọc dở, còn trong cây.
    unreadable: u32,
}

impl Tree {
    /// Cây chỉ có thư mục gốc.
    pub(super) fn new(root_name: &[u16]) -> Self {
        let mut tree = Self { nodes: Vec::new(), names: Vec::new(), removed: 0, unreadable: 0 };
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

    /// Thêm con vào đầu danh sách của `parent`. File cộng `size` vào nó và mọi cấp trên.
    pub(super) fn add(&mut self, parent: u32, name: &[u16], flags: u8, size: u64, modified_ms: i64) -> u32 {
        let id = self.push(parent, name, flags, modified_ms);
        self.nodes[id as usize].next_sibling = self.nodes[parent as usize].first_child;
        self.nodes[parent as usize].first_child = id;
        if flags & DIR == 0 {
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

    /// Chừa chỗ cho chừng này nút và ký tự tên. Chỉ xin dư một ít, vì sau khi quét xong bộ nhớ
    /// đã được thu gọn, và để `Vec` tự xin thì nó xin gấp đôi.
    pub(super) fn reserve(&mut self, nodes: usize, units: usize) {
        fn grow<T>(vec: &mut Vec<T>, more: usize) {
            if vec.capacity() - vec.len() < more {
                vec.reserve_exact(more + vec.len() / 16 + 256);
            }
        }
        grow(&mut self.nodes, nodes);
        grow(&mut self.names, units);
    }

    /// Đổi cỡ một file, sửa luôn tổng của mọi cấp trên.
    pub(super) fn resize(&mut self, id: u32, size: u64) {
        let old = self.nodes[id as usize].size;
        let mut at = id;
        while at != NONE {
            let node = &mut self.nodes[at as usize];
            node.size = node.size - old + size;
            at = node.parent;
        }
    }

    /// Gỡ các con này của `parent` cùng mọi thứ bên dưới, trừ chúng khỏi mọi cấp trên.
    pub(super) fn remove(&mut self, parent: u32, gone: &HashSet<u32>) {
        if gone.is_empty() {
            return;
        }
        let kept: Vec<u32> = self.children(parent).filter(|id| !gone.contains(id)).collect();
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

    /// Gỡ cả cây, kể cả gốc.
    pub(super) fn clear(&mut self) {
        self.discard(vec![ROOT]);
        let root = &mut self.nodes[ROOT as usize];
        (root.size, root.files) = (0, 0);
    }

    /// Đánh dấu các nút này và mọi nút bên dưới là đã gỡ.
    fn discard(&mut self, mut stack: Vec<u32>) {
        while let Some(id) = stack.pop() {
            stack.extend(self.children(id));
            let node = &mut self.nodes[id as usize];
            self.unreadable -= u32::from(node.flags & UNREADABLE != 0);
            node.flags |= REMOVED;
            self.removed += 1;
        }
    }

    /// Số nút đã gỡ mà còn chiếm bộ nhớ.
    pub(super) fn removed(&self) -> usize {
        self.removed
    }

    /// Nút này, hoặc cấp trên gần nhất còn trong cây nếu nó đã bị gỡ.
    pub(super) fn living(&self, id: u32) -> Option<u32> {
        let mut at = id;
        while self.nodes.get(at as usize)?.flags & REMOVED != 0 {
            at = self.nodes[at as usize].parent;
        }
        Some(at)
    }

    /// Tổng dung lượng và số file của cả cây.
    pub(super) fn totals(&self) -> (u64, u32) {
        let root = &self.nodes[ROOT as usize];
        (root.size, root.files)
    }

    pub(super) fn unreadable(&self) -> u32 {
        self.unreadable
    }

    /// Ghi nhận thư mục này đọc được hay không; trả về `true` nếu có thay đổi.
    pub(super) fn set_unreadable(&mut self, id: u32, on: bool) -> bool {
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

    pub(super) fn set_modified(&mut self, id: u32, modified_ms: i64) {
        self.nodes[id as usize].modified_ms = modified_ms;
    }

    /// Số nút, kể cả gốc và nút đã gỡ; mọi `id` đều nhỏ hơn số này.
    pub(super) fn len(&self) -> usize {
        self.nodes.len()
    }

    /// `None` nếu không có nút này, hoặc nó đã bị gỡ.
    pub(super) fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.get(id as usize).filter(|n| n.flags & REMOVED == 0)
    }

    /// Tên của một nút có thật.
    pub(super) fn name(&self, id: u32) -> &[u16] {
        let node = &self.nodes[id as usize];
        &self.names[node.name_start as usize..][..node.name_len as usize]
    }

    pub(super) fn children(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        let first = self.node(id).map_or(NONE, |n| n.first_child);
        std::iter::successors((first != NONE).then_some(first), |&at| {
            let next = self.nodes[at as usize].next_sibling;
            (next != NONE).then_some(next)
        })
    }

    /// Con mang tên này, không phân biệt hoa thường. Ưu tiên tên trùng hệt, vì thư mục
    /// bật phân biệt hoa thường có thể chứa cả "a" lẫn "A".
    pub(super) fn child(&self, parent: u32, name: &[u16]) -> Option<u32> {
        self.children(parent)
            .find(|&id| self.name(id) == name)
            .or_else(|| self.children(parent).find(|&id| same_name_ignoring_case(self.name(id), name)))
    }

    pub(super) fn row(&self, id: u32) -> Option<SpaceRow> {
        let node = self.node(id)?;
        let name = OsString::from_wide(self.name(id));
        let kind = if node.flags & DIR != 0 { Kind::Folder } else { Kind::File };
        let ext = match kind {
            Kind::File => Path::new(&name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default(),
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

    /// Đường dẫn của nút, ghép từ đường dẫn của gốc. Chưa thêm `\\?\`.
    pub(super) fn path(&self, root: &Path, id: u32) -> Option<PathBuf> {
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

    /// Trả lại phần bộ nhớ dư sau khi quét xong.
    pub(super) fn shrink(&mut self) {
        self.nodes.shrink_to_fit();
        self.names.shrink_to_fit();
    }
}

#[cfg(test)]
impl Tree {
    /// Số chỗ đã xin mà chưa dùng.
    pub(super) fn spare(&self) -> usize {
        self.nodes.capacity() - self.nodes.len() + self.names.capacity() - self.names.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

        tree.resize(first, 50);
        assert_eq!(tree.totals(), (55, 2));
        tree.clear();
        assert!(tree.node(ROOT).is_none() && tree.node(first).is_none());
        assert_eq!((tree.totals(), tree.living(first)), ((0, 0), None));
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
