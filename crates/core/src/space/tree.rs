//! Cây dung lượng: mọi nút nằm chung một mảng, tên UTF-16 nằm chung một bộ đệm,
//! để một triệu file tốn dưới khoảng 120 MB.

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
}

impl Tree {
    /// Cây chỉ có thư mục gốc.
    pub(super) fn new(root_name: &[u16]) -> Self {
        let mut tree = Self { nodes: Vec::new(), names: Vec::new() };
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

    pub(super) fn mark(&mut self, id: u32, flags: u8) {
        self.nodes[id as usize].flags |= flags;
    }

    pub(super) fn set_modified(&mut self, id: u32, modified_ms: i64) {
        self.nodes[id as usize].modified_ms = modified_ms;
    }

    /// Số nút, kể cả gốc; mọi `id` đều nhỏ hơn số này.
    pub(super) fn len(&self) -> usize {
        self.nodes.len()
    }

    pub(super) fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.get(id as usize)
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
}
