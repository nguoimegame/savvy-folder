//! Chỉ mục tên: mọi tên đã bỏ dấu nằm liền nhau trong một chuỗi, vị trí trong mảng là `id` của cây.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::ops::Range;

use super::{Item, Query};
use crate::listing::SortKey;
use crate::space::filter::fold_into;
use crate::space::tree::{DIR, HIDDEN, NONE, Tree};
use crate::text::push_sort_key;

/// Nằm bên trong thư mục đang tìm và còn trong cây.
const INSIDE: u8 = 1;
/// Chính nó, hoặc một cấp trên tính tới thư mục đang tìm, bị ẩn.
const UNSEEN: u8 = 2;
const FOLDER: u8 = 4;

/// Từ chừng này mục trở xuống thì tự tính khóa rồi sắp xếp, nhanh hơn đi hết thứ tự tính sẵn.
const DIRECT_LIMIT: usize = 20_000;
/// Ít hơn chừng này thì mở thêm luồng còn chậm hơn.
const WORTH_SPLITTING: usize = 10_000;

pub(crate) struct Index {
    /// Các tên đã bỏ dấu, sau mỗi tên là `\0`.
    text: String,
    /// Vị trí của dấu `\0` sau mỗi tên.
    ends: Vec<u32>,
    marks: Vec<u8>,
    scope: u32,
    orders: [Option<Order>; 3],
    direct_limit: usize,
}

impl Index {
    pub(crate) fn new() -> Self {
        Self {
            text: String::new(),
            ends: Vec::new(),
            marks: Vec::new(),
            scope: 0,
            orders: [None, None, None],
            direct_limit: DIRECT_LIMIT,
        }
    }

    /// Thêm tối đa `limit` nút chưa có; trả về số nút còn lại.
    pub(crate) fn extend(&mut self, tree: &Tree, limit: usize) -> usize {
        let from = self.ends.len();
        let to = tree.len().min(from.saturating_add(limit));
        // Chỉ xin dư một ít; để các mảng tự xin thì chúng xin gấp đôi.
        if self.ends.capacity() < to {
            let more = to - from + from / 8;
            self.ends.reserve_exact(more);
            self.marks.reserve_exact(more);
        }
        let mut folded = String::new();
        for id in from as u32..to as u32 {
            let name = tree.name(id);
            // Mỗi đơn vị UTF-16 thành tối đa 3 byte.
            if self.text.capacity() - self.text.len() < name.len() * 3 + 1 {
                self.text.reserve_exact(self.text.len() / 8 + name.len() * 3 + 4_096);
            }
            if name.iter().all(|&unit| unit < 0x80) {
                self.text.extend(name.iter().map(|&unit| (unit as u8).to_ascii_lowercase() as char));
            } else {
                fold_into(&String::from_utf16_lossy(name), &mut folded);
                self.text.push_str(&folded);
            }
            self.ends.push(self.text.len() as u32);
            self.text.push('\0');
            let mark = self.mark_of(tree, id);
            self.marks.push(mark);
        }
        tree.len() - to
    }

    /// Đổi thư mục đang tìm, và tính lại dấu của mọi nút đã có.
    pub(crate) fn mark(&mut self, tree: &Tree, scope: u32) {
        self.scope = scope;
        for id in 0..self.marks.len() as u32 {
            self.marks[id as usize] = self.mark_of(tree, id);
        }
    }

    /// Cha luôn đứng trước con, nên dấu của cha đã có sẵn.
    fn mark_of(&self, tree: &Tree, id: u32) -> u8 {
        let Some(node) = tree.node(id) else { return 0 };
        let folder = if node.flags & DIR != 0 { FOLDER } else { 0 };
        let above = match node.parent {
            NONE => 0,
            parent if parent == self.scope => INSIDE,
            parent => self.marks[parent as usize] & (INSIDE | UNSEEN),
        };
        if id == self.scope || above & INSIDE == 0 {
            return folder;
        }
        above | folder | if node.flags & HIDDEN != 0 { UNSEEN } else { 0 }
    }

    pub(crate) fn len(&self) -> usize {
        self.ends.len()
    }

    fn start(&self, id: u32) -> usize {
        if id == 0 { 0 } else { self.ends[id as usize - 1] as usize + 1 }
    }

    fn name(&self, id: u32) -> &str {
        &self.text[self.start(id)..self.ends[id as usize] as usize]
    }

    /// Các mục khớp theo thứ tự `id`: (hiện, ẩn). `among` là kết quả cũ để lọc tiếp; `None` là mọi
    /// nút từ `from`.
    pub(crate) fn search(&self, tree: &Tree, query: &Query, from: u32, among: Option<&[u32]>) -> (Vec<u32>, Vec<u32>) {
        if query.is_empty() {
            return Default::default();
        }
        let details = query.needs_details();
        let anchor = query.anchor();
        let parts = match among {
            Some(ids) => split(ids.len(), |part| {
                let mut found = Matches::new(self, tree, query, details);
                ids[part].iter().for_each(|&id| found.check(id));
                found.out
            }),
            None => split(self.len().saturating_sub(from as usize), |part| {
                let mut found = Matches::new(self, tree, query, details);
                let ids = from + part.start as u32..from + part.end as u32;
                match &anchor {
                    Some(anchor) => self.each_containing(anchor, ids, |id| found.check(id)),
                    None => ids.for_each(|id| found.check(id)),
                }
                found.out
            }),
        };
        parts.into_iter().reduce(|mut all, part| {
            all.0.extend(part.0);
            all.1.extend(part.1);
            all
        }).unwrap_or_default()
    }

    /// Gọi `found` với từng mục có `anchor` trong tên, bằng một lượt quét qua cả đoạn chữ.
    fn each_containing(&self, anchor: &str, ids: Range<u32>, mut found: impl FnMut(u32)) {
        if ids.is_empty() {
            return;
        }
        let start = self.start(ids.start);
        let text = &self.text[start..self.ends[ids.end as usize - 1] as usize];
        let mut id = ids.start;
        let mut done = 0;
        for (at, _) in text.match_indices(anchor) {
            let at = start + at;
            if at < done {
                continue;
            }
            while (self.ends[id as usize] as usize) < at {
                id += 1;
            }
            done = self.ends[id as usize] as usize;
            found(id);
        }
    }

    /// Các cấp trên của mục này bên trong thư mục đang tìm, từ ngoài vào.
    fn ancestors(&self, tree: &Tree, id: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let mut at = tree.node(id).map_or(NONE, |n| n.parent);
        while at != self.scope && at != NONE {
            out.push(at);
            at = tree.node(at).map_or(NONE, |n| n.parent);
        }
        out.reverse();
        out
    }

    /// Thư mục chứa, tính từ thư mục đang tìm; ngay trong đó thì là "".
    pub(crate) fn folder_of(&self, tree: &Tree, id: u32) -> String {
        let names = self.ancestors(tree, id).into_iter().map(|at| String::from_utf16_lossy(tree.name(at)));
        names.collect::<Vec<_>>().join("\\")
    }

    /// Thư mục đứng trước, rồi theo `key`, rồi theo tên; `desc` đảo ngược trong từng nhóm.
    pub(crate) fn sort(&self, tree: &Tree, ids: &mut Vec<u32>, key: SortKey, desc: bool) {
        if ids.len() > self.direct_limit
            && let Some(order) = self.order(key)
        {
            *ids = order.pick(ids, desc);
            return;
        }
        let file = |at: usize| self.marks[ids[at] as usize] & FOLDER == 0;
        let keys = Keys::of(tree, ids.len(), |at| ids[at]);
        let order = keys.order(file, |at| value(tree, ids[at], key), |at| ids[at]);
        *ids = order.iter(desc).collect();
    }

    pub(crate) fn set_order(&mut self, key: SortKey, order: Order) {
        self.orders[key as usize] = Some(order);
    }

    /// Thứ tự tính sẵn, nếu nó có đủ mọi nút.
    pub(crate) fn order(&self, key: SortKey) -> Option<&Order> {
        self.orders[key as usize].as_ref().filter(|order| order.ids.len() == self.len())
    }

    #[cfg(test)]
    fn capacity_bytes(&self) -> usize {
        let orders: usize = self.orders.iter().flatten().map(|order| order.ids.capacity()).sum();
        self.text.capacity() + (self.ends.capacity() + orders) * 4 + self.marks.capacity()
    }

    /// Gọi khi cây đổi.
    pub(crate) fn forget_orders(&mut self) {
        self.orders = [None, None, None];
    }
}

/// Một luồng đang xét các mục.
struct Matches<'a> {
    index: &'a Index,
    tree: &'a Tree,
    query: &'a Query,
    details: bool,
    /// Đường dẫn đã bỏ dấu của thư mục vừa xét, vì các mục cạnh nhau thường chung thư mục.
    folder: RefCell<(u32, String)>,
    out: (Vec<u32>, Vec<u32>),
}

impl<'a> Matches<'a> {
    fn new(index: &'a Index, tree: &'a Tree, query: &'a Query, details: bool) -> Self {
        Self { index, tree, query, details, folder: RefCell::new((NONE, String::new())), out: Default::default() }
    }

    fn check(&mut self, id: u32) {
        let mark = self.index.marks[id as usize];
        if mark & INSIDE == 0 {
            return;
        }
        let name = self.index.name(id);
        let (size, modified_ms) = match self.tree.node(id) {
            Some(node) if self.details => (self.tree.full_size(id), node.modified_ms),
            _ => (0, 0),
        };
        let path = || self.path(id, name);
        if self.query.matches(&Item { name, path: &path, size, modified_ms, folder: mark & FOLDER != 0 }) {
            let out = if mark & UNSEEN == 0 { &mut self.out.0 } else { &mut self.out.1 };
            out.push(id);
        }
    }

    fn path(&self, id: u32, name: &str) -> String {
        let mut folder = self.folder.borrow_mut();
        let parent = self.tree.node(id).map_or(NONE, |n| n.parent);
        if folder.0 != parent {
            folder.0 = parent;
            folder.1.clear();
            for at in self.index.ancestors(self.tree, id) {
                folder.1.push_str(self.index.name(at));
                folder.1.push('\\');
            }
        }
        let mut path = String::with_capacity(folder.1.len() + name.len());
        path.push_str(&folder.1);
        path.push_str(name);
        path
    }
}

/// Thứ tự của mọi nút trong cây theo một cột, chiều tăng.
pub(crate) struct Order {
    /// Thư mục đứng trước.
    ids: Vec<u32>,
    folders: usize,
}

impl Order {
    /// Giá trị của cột này cho mọi nút. Tách riêng để chỉ giữ khóa của cây trong chốc lát.
    pub(crate) fn values(tree: &Tree, key: SortKey) -> Vec<i64> {
        (0..tree.len() as u32).map(|id| value(tree, id, key)).collect()
    }

    /// Từ thứ tự theo tên này thành thứ tự theo giá trị; bằng nhau thì giữ theo tên.
    pub(crate) fn by_value(&self, values: &[i64]) -> Order {
        let mut sorted: Vec<(bool, i64, u32)> = (0u32..)
            .zip(&self.ids)
            .map(|(at, &id)| (at as usize >= self.folders, values[id as usize], at))
            .collect();
        sort_in_parallel(&mut sorted, Ord::cmp);
        Order { ids: sorted.into_iter().map(|(.., at)| self.ids[at as usize]).collect(), folders: self.folders }
    }

    fn iter(&self, desc: bool) -> impl Iterator<Item = u32> + '_ {
        let (folders, files) = self.ids.split_at(self.folders);
        let walk = move |ids: &'_ [u32], at: usize| ids[if desc { ids.len() - 1 - at } else { at }];
        (0..folders.len()).map(move |at| walk(folders, at)).chain((0..files.len()).map(move |at| walk(files, at)))
    }

    /// Các mục này, xếp theo thứ tự có sẵn.
    fn pick(&self, ids: &[u32], desc: bool) -> Vec<u32> {
        let mut wanted = vec![0u64; self.ids.len() / 64 + 1];
        for &id in ids {
            wanted[id as usize / 64] |= 1 << (id % 64);
        }
        let mut out = Vec::with_capacity(ids.len());
        out.extend(self.iter(desc).filter(|&id| wanted[id as usize / 64] >> (id % 64) & 1 != 0));
        out
    }
}

/// Khóa sắp xếp theo tên của mọi nút, gom dần để không giữ khóa của cây quá lâu.
#[derive(Default)]
pub(crate) struct NameKeys {
    keys: Keys,
    files: Vec<bool>,
}

impl NameKeys {
    /// Thêm tối đa `limit` nút chưa có; trả về số nút còn lại.
    pub(crate) fn extend(&mut self, tree: &Tree, limit: usize) -> usize {
        let from = self.files.len();
        let to = tree.len().min(from.saturating_add(limit));
        self.keys.append(Keys::of(tree, to - from, |at| (from + at) as u32));
        // Nút đã gỡ xếp vào đâu cũng được, vì không bao giờ là kết quả.
        self.files.extend((from..to).map(|id| tree.node(id as u32).is_none_or(|n| n.flags & DIR == 0)));
        tree.len() - to
    }

    pub(crate) fn into_order(self) -> Order {
        self.keys.order(|at| self.files[at], |_| 0, |at| at as u32)
    }
}

/// Các khóa sắp xếp nằm chung một bộ đệm.
#[derive(Default)]
struct Keys {
    bytes: Vec<u8>,
    ends: Vec<usize>,
}

/// Đủ để so phần lớn các cặp mà không phải đọc khóa của chúng.
struct Entry {
    file: bool,
    value: i64,
    /// 8 byte đầu của khóa.
    prefix: u64,
    at: u32,
    id: u32,
}

impl Keys {
    fn of(tree: &Tree, count: usize, id: impl Fn(usize) -> u32 + Sync) -> Self {
        let parts = split(count, |part| {
            let mut keys = Keys::default();
            for at in part {
                push_sort_key(tree.name(id(at)), &mut keys.bytes);
                keys.ends.push(keys.bytes.len());
            }
            keys
        });
        parts.into_iter().reduce(|mut all, part| {
            all.append(part);
            all
        }).unwrap_or_default()
    }

    fn append(&mut self, other: Keys) {
        let base = self.bytes.len();
        self.bytes.extend_from_slice(&other.bytes);
        self.ends.extend(other.ends.iter().map(|end| base + end));
    }

    fn get(&self, at: usize) -> &[u8] {
        let start = if at == 0 { 0 } else { self.ends[at - 1] };
        &self.bytes[start..self.ends[at]]
    }

    fn order(
        &self,
        file: impl Fn(usize) -> bool,
        value: impl Fn(usize) -> i64,
        id: impl Fn(usize) -> u32,
    ) -> Order {
        let entry = |at: usize| {
            let key = self.get(at);
            let mut prefix = [0; 8];
            let len = key.len().min(8);
            prefix[..len].copy_from_slice(&key[..len]);
            Entry { file: file(at), value: value(at), prefix: u64::from_be_bytes(prefix), at: at as u32, id: id(at) }
        };
        let mut entries: Vec<Entry> = (0..self.ends.len()).map(entry).collect();
        sort_in_parallel(&mut entries, |a, b| {
            (a.file, a.value, a.prefix)
                .cmp(&(b.file, b.value, b.prefix))
                .then_with(|| self.get(a.at as usize).cmp(self.get(b.at as usize)))
                .then(a.id.cmp(&b.id))
        });
        let folders = entries.partition_point(|entry| !entry.file);
        Order { ids: entries.into_iter().map(|entry| entry.id).collect(), folders }
    }
}

fn value(tree: &Tree, id: u32, key: SortKey) -> i64 {
    match (key, tree.node(id)) {
        (SortKey::Modified, Some(node)) => node.modified_ms,
        // Danh sách thư mục cũng xếp các thư mục theo tên ở cột này.
        (SortKey::Size, Some(node)) if node.flags & DIR == 0 => {
            tree.full_size(id) as i64
        }
        _ => 0,
    }
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(8))
}

/// Chia `0..count` cho các luồng; kết quả theo đúng thứ tự các phần.
fn split<T: Send>(count: usize, work: impl Fn(Range<usize>) -> T + Sync) -> Vec<T> {
    let parts = if count < WORTH_SPLITTING { 1 } else { threads() };
    if parts == 1 {
        return vec![work(0..count)];
    }
    let work = &work;
    std::thread::scope(|scope| {
        let running: Vec<_> =
            (0..parts).map(|i| scope.spawn(move || work(count * i / parts..count * (i + 1) / parts))).collect();
        running.into_iter().map(|part| part.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).collect()
    })
}

/// Mỗi luồng sắp xếp một phần, rồi `sort_by` nhận ra các phần đã có thứ tự và chỉ trộn chúng lại.
fn sort_in_parallel<T: Send>(items: &mut [T], compare: impl Fn(&T, &T) -> Ordering + Sync) {
    if items.len() >= WORTH_SPLITTING {
        let part = items.len().div_ceil(threads());
        std::thread::scope(|scope| {
            for part in items.chunks_mut(part) {
                scope.spawn(|| part.sort_unstable_by(&compare));
            }
        });
    }
    items.sort_by(compare);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::tree::{DIR, HIDDEN, ROOT};

    const NOW: i64 = 1_800_000_000_000;

    fn wide(name: &str) -> Vec<u16> {
        name.encode_utf16().collect()
    }

    fn query(text: &str) -> Query {
        Query::parse(text, NOW).unwrap()
    }

    fn indexed(tree: &Tree, scope: u32) -> Index {
        let mut index = Index::new();
        index.mark(tree, scope);
        assert_eq!(index.extend(tree, usize::MAX), 0);
        index
    }

    /// Tính sẵn cả ba thứ tự.
    fn prepare(index: &mut Index, tree: &Tree, step: usize) {
        let mut keys = NameKeys::default();
        while keys.extend(tree, step) > 0 {}
        let by_name = keys.into_order();
        for key in [SortKey::Modified, SortKey::Size] {
            index.set_order(key, by_name.by_value(&Order::values(tree, key)));
        }
        index.set_order(SortKey::Name, by_name);
    }

    #[test]
    fn finds_names_at_every_level() {
        let mut tree = Tree::new(&wide("ke"));
        let top = tree.add(ROOT, &wide("Kế.txt"), 0, 1, 0);
        let dir = tree.add(ROOT, &wide("docs"), DIR, 0, 0);
        let sub = tree.add(dir, &wide("Quý 1"), DIR, 0, 0);
        let deep = tree.add(sub, &wide("ke hoach.pdf"), 0, 1, 0);
        let index = indexed(&tree, ROOT);
        let found = |index: &Index, tree: &Tree, text: &str| index.search(tree, &query(text), 0, None).0;
        assert_eq!(found(&index, &tree, "ke"), [top, deep]);
        assert_eq!(found(&index, &tree, r"1\ke"), [deep]);
        assert_eq!(found(&index, &tree, "folder:"), [dir, sub]);
        assert!(found(&index, &tree, "").is_empty());
        assert_eq!((index.folder_of(&tree, deep), index.folder_of(&tree, top)), (r"docs\Quý 1".into(), String::new()));

        // Chỉ trong thư mục con; đường dẫn cũng tính từ đó, và chính nó không phải kết quả.
        let inside = indexed(&tree, dir);
        assert_eq!(found(&inside, &tree, "ke"), [deep]);
        assert!(found(&inside, &tree, "docs").is_empty() && found(&inside, &tree, r"docs\").is_empty());
        assert_eq!(inside.folder_of(&tree, deep), "Quý 1");

        let mut index = index;
        tree.remove(ROOT, &[dir].into());
        index.mark(&tree, ROOT);
        assert_eq!(found(&index, &tree, "ke"), [top]);
    }

    #[test]
    fn hidden_is_relative_to_the_scope() {
        let mut tree = Tree::new(&wide("r"));
        let app = tree.add(ROOT, &wide("AppData"), DIR | HIDDEN, 0, 0);
        let x = tree.add(app, &wide("x"), DIR, 0, 0);
        let a = tree.add(x, &wide("a.txt"), 0, 1, 0);
        let git = tree.add(x, &wide(".git"), DIR | HIDDEN, 0, 0);
        let b = tree.add(git, &wide("b.txt"), 0, 1, 0);
        let search = |scope| indexed(&tree, scope).search(&tree, &query(".txt"), 0, None);
        assert_eq!(search(ROOT), (vec![], vec![a, b]));
        assert_eq!(search(app), (vec![a], vec![b]));
        assert_eq!(search(git), (vec![b], vec![]));
    }

    #[test]
    fn odd_names_are_safe() {
        let mut tree = Tree::new(&wide("r"));
        let nfd = tree.add(ROOT, &wide("Ke\u{302}\u{301} hoa\u{323}ch 😀.txt"), 0, 1, 0);
        let broken = tree.add(ROOT, &[0xD800, u16::from(b'k')], 0, 1, 0);
        let long = tree.add(ROOT, &wide(&"ế".repeat(255)), 0, 1, 0);
        tree.add(ROOT, &wide("ab"), 0, 1, 0);
        tree.add(ROOT, &wide("cd"), 0, 1, 0);
        let index = indexed(&tree, ROOT);
        let found = |text: &str| index.search(&tree, &query(text), 0, None).0;
        assert_eq!(found("\"ke hoach\""), [nfd]);
        assert_eq!(found("😀"), [nfd]);
        assert_eq!(found("k"), [nfd, broken]);
        assert_eq!(found("eee"), [long]);
        assert!(found("bc").is_empty());
        let mut ids = vec![long, broken, nfd];
        index.sort(&tree, &mut ids, SortKey::Name, false);
        assert_eq!(ids.len(), 3);
    }

    /// Cây cỡ vừa, tên và thư mục trộn lẫn.
    fn forest(count: u32) -> Tree {
        let words = ["Kế hoạch", "báo cáo", "keo", "IMG", "ghi chú", "x"];
        let exts = [".pdf", ".TXT", "", ".jpg"];
        let mut tree = Tree::new(&wide("r"));
        let mut dirs = vec![ROOT];
        for i in 0..count {
            let parent = dirs[(i as usize * 7) % dirs.len()];
            let name = format!("{} {}", words[i as usize % 6], i % 97);
            if i % 9 == 0 {
                let flags = if i % 5 == 0 { DIR | HIDDEN } else { DIR };
                dirs.push(tree.add(parent, &wide(&name), flags, 0, NOW - i64::from(i)));
            } else {
                let name = name + exts[i as usize % 4];
                tree.add(parent, &wide(&name), 0, u64::from(i * 31 % 500), NOW - i64::from(i % 50));
            }
        }
        tree
    }

    #[test]
    fn extending_in_steps_gives_the_same_answer() {
        let tree = forest(3_000);
        let whole = indexed(&tree, ROOT);
        let mut steps = Index::new();
        steps.mark(&tree, ROOT);
        while steps.extend(&tree, 7) > 0 {}
        assert_eq!((steps.len(), whole.len()), (tree.len(), tree.len()));

        let texts = ["k", "ke", "ke h", "ke hoach .pdf", "ke|img", "!ke", "*.txt", "ext:jpg size:>100", r"9\", r"h 9\k", "file:"];
        for text in texts {
            let all = whole.search(&tree, &query(text), 0, None);
            assert!(!all.0.is_empty(), "{text}");
            assert_eq!(steps.search(&tree, &query(text), 0, None), all, "{text}");
            // Đường tắt qua đoạn chữ bắt buộc không được bỏ sót mục nào.
            let every: Vec<u32> = (0..tree.len() as u32).collect();
            assert_eq!(whole.search(&tree, &query(text), 0, Some(&every)), all, "{text}");
            // Tìm hai nửa rồi ghép lại.
            let late = whole.search(&tree, &query(text), 1_500, None);
            assert!(all.0.ends_with(&late.0) && late.0.iter().all(|&id| id >= 1_500));
            for older in texts {
                if query(text).narrows(&query(older)) {
                    let (shown, hidden) = whole.search(&tree, &query(older), 0, None);
                    let mut again = whole.search(&tree, &query(text), 0, Some(&shown));
                    again.1.extend(whole.search(&tree, &query(text), 0, Some(&hidden)).1);
                    assert_eq!(again, all, "{older} -> {text}");
                }
            }
        }
    }

    #[test]
    fn precomputed_orders_change_nothing() {
        let tree = forest(3_000);
        let slow = indexed(&tree, ROOT);
        let mut fast = indexed(&tree, ROOT);
        prepare(&mut fast, &tree, 100);
        fast.direct_limit = 0;
        for key in [SortKey::Name, SortKey::Modified, SortKey::Size] {
            for desc in [false, true] {
                let (mut a, hidden) = slow.search(&tree, &query("ke"), 0, None);
                a.extend(hidden);
                let mut b = a.clone();
                slow.sort(&tree, &mut a, key, desc);
                fast.sort(&tree, &mut b, key, desc);
                assert!(a.len() > 500, "{}", a.len());
                assert_eq!(a, b, "{key:?} {desc}");
            }
        }
        fast.forget_orders();
        assert!(fast.order(SortKey::Name).is_none());
    }

    #[test]
    fn sorts_like_the_folder_list() {
        use crate::listing::{ListEvent, Listing, View};
        let d = tempfile::tempdir().unwrap();
        let mut tree = Tree::new(&wide("r"));
        for i in 0..200u64 {
            let name = format!("{} {}", ["đ", "Đá", "e", "É", "a", "z"][i as usize % 6], i * 7 % 200);
            let path = d.path().join(&name);
            let modified = NOW - (i % 13) as i64 * 60_000;
            if i % 10 == 0 {
                std::fs::create_dir(&path).unwrap();
                let read = std::fs::metadata(&path).unwrap().modified().unwrap();
                let ms = read.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
                tree.add(ROOT, &wide(&name), DIR, 0, ms);
            } else {
                std::fs::write(&path, vec![0; (i % 17) as usize]).unwrap();
                let time = std::time::UNIX_EPOCH + std::time::Duration::from_millis(modified as u64);
                std::fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
                tree.add(ROOT, &wide(&name), 0, i % 17, modified);
            }
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let listing = Listing::open(d.path(), View::default(), move |e| {
            let _ = tx.send(e);
        });
        while !matches!(rx.recv().unwrap(), ListEvent::Done { .. }) {}
        let index = indexed(&tree, ROOT);
        for key in [SortKey::Name, SortKey::Modified, SortKey::Size] {
            for desc in [false, true] {
                listing.set_view(View { key, desc, ..View::default() });
                let expected: Vec<String> = listing.page(0, 500).rows.into_iter().map(|r| r.name).collect();
                let mut ids: Vec<u32> = (1..tree.len() as u32).collect();
                index.sort(&tree, &mut ids, key, desc);
                let names: Vec<String> = ids.iter().map(|&id| String::from_utf16_lossy(tree.name(id))).collect();
                assert_eq!(names, expected, "{key:?} {desc}");
            }
        }
    }

    /// 2 triệu mục, 20 mục mỗi thư mục, tên 12 đến 40 ký tự, một phần ba có dấu.
    fn two_million() -> Tree {
        let plain = ["report", "invoice", "holiday photo", "readme", "component", "setup data", "music", "keynote"];
        let accented = ["kế hoạch", "báo cáo tháng", "hợp đồng", "ảnh gia đình", "đề cương ôn thi"];
        let exts = ["pdf", "docx", "jpg", "txt", "rs", "json", "mp4", "png"];
        let mut tree = Tree::new(&wide("r"));
        let mut dirs = std::collections::VecDeque::from([ROOT]);
        let mut random = 12_345u32;
        while tree.len() < 2_000_000 {
            let parent = dirs.pop_front().unwrap();
            for i in 0..20 {
                random ^= random << 13;
                random ^= random >> 17;
                random ^= random << 5;
                let pick = random as usize;
                let word = if pick % 3 == 0 { accented[pick / 7 % 5] } else { plain[pick / 7 % 8] };
                let modified = NOW - i64::from(random % 100_000_000) * 1_000;
                let mut name = format!("{word} {:07}", random % 10_000_000);
                if i < 2 {
                    if pick % 50 == 0 {
                        name = "docs".into();
                    }
                    dirs.push_back(tree.add(parent, &wide(&name), DIR, 0, modified));
                } else {
                    if pick % 4 == 0 {
                        name += " bản cuối cùng";
                    }
                    let name = format!("{name}.{}", exts[pick / 11 % 8]);
                    tree.add(parent, &wide(&name), 0, u64::from(random % 5_000_000), modified);
                }
            }
        }
        // Như bộ quét làm khi quét xong.
        tree.shrink();
        tree
    }

    #[test]
    #[ignore = "đo thời gian; chạy với --release"]
    fn two_million_names() {
        use std::time::{Duration, Instant};
        let tree = two_million();
        let start = Instant::now();
        let mut index = indexed(&tree, ROOT);
        println!("index={:?} nodes={}", start.elapsed(), tree.len());
        let start = Instant::now();
        prepare(&mut index, &tree, 20_000);
        println!("orders={:?}", start.elapsed());

        let mut slow = Vec::new();
        for (text, limit) in [
            ("ke", 50), ("hoach", 50), ("e", 50), ("*.pdf", 50), ("ext:pdf size:>1mb", 50), ("file:", 50), (r"docs\ke", 150),
        ] {
            let query = query(text);
            let mut times = [(); 5].map(|()| {
                let start = Instant::now();
                let (mut ids, _) = index.search(&tree, &query, 0, None);
                let searched = start.elapsed();
                index.sort(&tree, &mut ids, SortKey::Name, false);
                (start.elapsed(), searched, ids.len())
            });
            times.sort();
            let (total, searched, found) = times[2];
            println!("{text:20} found={found:8} search={searched:?} total={total:?}");
            assert!(found > 0, "{text}");
            if total >= Duration::from_millis(limit) {
                slow.push(text);
            }
        }
        let bytes = tree.capacity_bytes() + index.capacity_bytes();
        println!("memory={} MB, tree={} MB", bytes >> 20, tree.capacity_bytes() >> 20);
        assert!(slow.is_empty(), "{slow:?}");
        assert!(bytes < 320 << 20);
    }
}
