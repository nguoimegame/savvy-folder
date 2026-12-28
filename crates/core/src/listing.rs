use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as Atomic};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::attributes::{ATTR_DIRECTORY, ATTR_HIDDEN, ATTR_PINNED, ATTR_SYSTEM, is_cloud_only};
use crate::clock::{now_ms, unix_ms};
use crate::error::{ErrorCode, SfeError};
use crate::path::exact;
use crate::sync::lock;
use crate::text::{extension, fold, sort_key};
use crate::watch::Changes;
use crate::groups::{Group, Grouper};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Folder,
    File,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortKey {
    #[default]
    Name,
    Modified,
    Size,
    Type,
    Created,
    /// Hai cột này đọc từ nội dung từng file, chỉ khi được yêu cầu (`add_properties`).
    Dimensions,
    Author,
}

impl SortKey {
    pub fn is_property(self) -> bool {
        matches!(self, SortKey::Dimensions | SortKey::Author)
    }
}

/// Thuộc tính đọc từ nội dung file; chuỗi rỗng là không có.
#[derive(Debug, Clone, Default)]
pub struct Properties {
    pub dimensions: String,
    pub author: String,
}

/// Giá trị để so của một thuộc tính: kích thước ảnh theo số điểm ảnh, còn lại theo chữ.
fn property_key(value: &str, key: SortKey) -> (u64, String) {
    if key != SortKey::Dimensions {
        return (0, fold(value));
    }
    let sides = value.split(|c: char| !c.is_ascii_digit()).filter_map(|part| part.parse::<u64>().ok());
    (sides.reduce(u64::saturating_mul).unwrap_or(0), String::new())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct View {
    pub key: SortKey,
    pub desc: bool,
    pub filter: String,
    pub show_hidden: bool,
    /// File hệ thống được bảo vệ (ẩn + hệ thống) chỉ hiện khi bật cả hai.
    pub show_system: bool,
    /// Gom các mục thành nhóm theo cột này.
    pub group: Option<SortKey>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: u32,
    pub name: String,
    pub ext: String,
    pub kind: Kind,
    pub size: Option<u64>,
    pub modified_ms: i64,
    pub created_ms: i64,
    pub cloud_only: bool,
    /// Trạng thái đồng bộ, chỉ có với mục trong OneDrive.
    pub sync: Option<SyncState>,
    /// Thư mục chứa, tính từ thư mục đang tìm. `None` khi đang duyệt một thư mục.
    pub folder: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncState {
    /// Chỉ có trên mây.
    Cloud,
    /// Đã tải về, Windows có thể bỏ đi khi cần chỗ.
    Local,
    /// Luôn giữ trên máy.
    Pinned,
}

fn sync_state(attributes: u32) -> SyncState {
    if attributes & ATTR_PINNED != 0 {
        SyncState::Pinned
    } else if is_cloud_only(attributes) {
        SyncState::Cloud
    } else {
        SyncState::Local
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub version: u64,
    pub total: u32,
    pub rows: Vec<Row>,
    /// Các nhóm theo thứ tự hiện; rỗng khi không nhóm.
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ListEvent {
    Progress { version: u64, total: u32 },
    Done { version: u64, total: u32 },
    /// Thư mục đổi trên đĩa sau khi đã đọc xong.
    Changed { version: u64, total: u32 },
    Failed { error: SfeError },
}

/// Gom các thay đổi đến liền nhau vào một lần đọc lại.
const SETTLE: Duration = Duration::from_millis(300);
/// Nhịp xem phiên đã đóng chưa trong lúc chờ thay đổi.
const POLL: Duration = Duration::from_millis(250);
/// Số mục đã đọc khi phát kết quả tạm.
const PROGRESS_AT: [usize; 3] = [256, 2_048, 16_384];
pub(crate) const PAGE_MAX: u32 = 500;

struct Entry {
    name: OsString,
    ext: String,
    folded: String,
    sort_key: Box<[u8]>,
    kind: Kind,
    size: u64,
    modified_ms: i64,
    created_ms: i64,
    hidden: bool,
    system: bool,
    cloud_only: bool,
    sync: SyncState,
    /// Đã biến mất khỏi thư mục. Mục vẫn giữ chỗ để `id` của các mục khác không đổi.
    gone: bool,
}

impl Entry {
    fn zipped(item: crate::archive::Item) -> Self {
        let name = OsString::from(&item.name);
        let wide: Vec<u16> = name.encode_wide().collect();
        let ext = if item.folder { String::new() } else { extension(&name) };
        Self {
            ext,
            folded: fold(&item.name),
            sort_key: sort_key(&wide),
            kind: if item.folder { Kind::Folder } else { Kind::File },
            size: item.size,
            modified_ms: item.modified_ms,
            created_ms: item.modified_ms,
            hidden: false,
            system: false,
            cloud_only: false,
            sync: SyncState::Local,
            gone: false,
            name,
        }
    }

    fn read(found: &std::fs::DirEntry) -> Option<Self> {
        // Trên Windows, metadata lấy từ kết quả liệt kê nên không tốn thêm lời gọi.
        let meta = found.metadata().ok()?;
        let attributes = meta.file_attributes();
        let kind = if attributes & ATTR_DIRECTORY != 0 { Kind::Folder } else { Kind::File };
        let name = found.file_name();
        let wide: Vec<u16> = name.encode_wide().collect();
        let ext = match kind {
            Kind::File => extension(&name),
            Kind::Folder => String::new(),
        };
        Some(Self {
            ext,
            folded: fold(&name.to_string_lossy()),
            sort_key: sort_key(&wide),
            kind,
            size: meta.file_size(),
            modified_ms: unix_ms(meta.last_write_time()),
            created_ms: unix_ms(meta.creation_time()),
            hidden: attributes & ATTR_HIDDEN != 0,
            cloud_only: is_cloud_only(attributes),
            system: attributes & ATTR_HIDDEN != 0 && attributes & ATTR_SYSTEM != 0,
            sync: sync_state(attributes),
            gone: false,
            name,
        })
    }
}

#[derive(Default)]
struct State {
    entries: Vec<Entry>,
    view: View,
    order: Vec<u32>,
    shown: Vec<bool>,
    groups: Vec<Group>,
    version: u64,
    /// Thuộc tính đã đọc, theo tên, kèm giờ sửa lúc đọc.
    properties: HashMap<String, (i64, Properties)>,
}

impl State {
    fn reorder(&mut self) {
        let needle = fold(&self.view.filter);
        let entries = &self.entries;
        let view = &self.view;
        let mut shown = vec![false; entries.len()];
        let mut order: Vec<u32> = (0..entries.len() as u32)
            .filter(|&i| {
                let e = &entries[i as usize];
                let keep = !e.gone
                    && (view.show_hidden || !e.hidden)
                    && (view.show_system || !e.system)
                    && (needle.is_empty() || e.folded.contains(&needle));
                shown[i as usize] = keep;
                keep
            })
            .collect();
        // Khóa nhóm tính một lần cho mỗi mục; rỗng khi không nhóm.
        let grouper = view.group.filter(|by| !by.is_property()).map(|by| Grouper::new(by, now_ms()));
        let keys: Vec<(u64, &str)> = match &grouper {
            Some(grouper) => entries
                .iter()
                .map(|e| grouper.key(e.kind == Kind::Folder, &e.folded, &e.ext, e.size, e.modified_ms))
                .collect(),
            None => Vec::new(),
        };
        // Như khóa nhóm: tính trong lúc so thì mỗi mục bị tính lại hàng chục lần.
        let property_keys: Vec<(u64, String)> = if view.key.is_property() {
            entries.iter().map(|e| self.property_key(e)).collect()
        } else {
            Vec::new()
        };
        let reverse_groups = view.desc && view.group == Some(view.key);
        order.sort_unstable_by(|&a, &b| {
            let (x, y) = (&entries[a as usize], &entries[b as usize]);
            if !keys.is_empty() {
                let grouped = keys[a as usize].cmp(&keys[b as usize]);
                if grouped != Ordering::Equal {
                    return if reverse_groups { grouped.reverse() } else { grouped };
                }
            }
            let folders_first = (x.kind == Kind::File).cmp(&(y.kind == Kind::File));
            if folders_first != Ordering::Equal {
                return folders_first;
            }
            let by_name = || x.sort_key.cmp(&y.sort_key).then_with(|| x.name.cmp(&y.name));
            let ordering = match view.key {
                SortKey::Name => by_name(),
                SortKey::Modified => x.modified_ms.cmp(&y.modified_ms).then_with(by_name),
                SortKey::Created => x.created_ms.cmp(&y.created_ms).then_with(by_name),
                SortKey::Size if x.kind == Kind::File => x.size.cmp(&y.size).then_with(by_name),
                SortKey::Size => by_name(),
                SortKey::Type => x.ext.cmp(&y.ext).then_with(by_name),
                SortKey::Dimensions | SortKey::Author => {
                    property_keys[a as usize].cmp(&property_keys[b as usize]).then_with(by_name)
                }
            };
            if view.desc { ordering.reverse() } else { ordering }
        });
        let groups = match &grouper {
            Some(grouper) => grouper.count(order.iter().map(|&i| keys[i as usize])),
            None => Vec::new(),
        };
        self.groups = groups;
        self.order = order;
        self.shown = shown;
        self.version += 1;
    }

    fn property_key(&self, e: &Entry) -> (u64, String) {
        let read = self.properties.get(e.name.to_string_lossy().as_ref());
        let value = read.map_or("", |(_, p)| if self.view.key == SortKey::Author { &p.author } else { &p.dimensions });
        property_key(value, self.view.key)
    }

    fn row(&self, id: u32, synced: bool) -> Row {
        let e = &self.entries[id as usize];
        Row {
            id,
            name: e.name.to_string_lossy().into_owned(),
            ext: e.ext.clone(),
            kind: e.kind,
            size: (e.kind == Kind::File).then_some(e.size),
            modified_ms: e.modified_ms,
            created_ms: e.created_ms,
            cloud_only: e.cloud_only,
            sync: synced.then_some(e.sync),
            folder: None,
        }
    }
}

/// Nội dung một thư mục đang mở. Giao diện chỉ xin từng đoạn qua `page`.
pub struct Listing {
    dir: PathBuf,
    /// Thư mục nằm trong OneDrive.
    synced: bool,
    /// Đang xem bên trong một file ZIP: các mục không có trên đĩa. Phải hỏi ổ đĩa mới biết, nên
    /// luồng nền tìm, không phải `open`.
    archive: OnceLock<Option<(PathBuf, String)>>,
    state: Mutex<State>,
    cancelled: AtomicBool,
}

impl Listing {
    pub fn open(dir: &Path, view: View, on_event: impl Fn(ListEvent) + Send + 'static) -> Arc<Listing> {
        Self::start(dir, view, false, on_event)
    }

    /// Như `open`, rồi tự đọc lại khi thư mục đổi, tới khi gọi `cancel`.
    pub fn watch(dir: &Path, view: View, on_event: impl Fn(ListEvent) + Send + 'static) -> Arc<Listing> {
        Self::start(dir, view, true, on_event)
    }

    /// Không đụng tới ổ đĩa hay mạng: người gọi là luồng vẽ cửa sổ.
    fn start(dir: &Path, view: View, live: bool, on_event: impl Fn(ListEvent) + Send + 'static) -> Arc<Listing> {
        let listing = Arc::new(Listing {
            synced: in_onedrive(&normalize(dir)),
            dir: normalize(dir),
            archive: OnceLock::new(),
            state: Mutex::new(State { view, ..State::default() }),
            cancelled: AtomicBool::new(false),
        });
        let worker = listing.clone();
        std::thread::spawn(move || {
            // Nghe từ trước khi đọc, để thay đổi trong lúc đọc không bị lọt.
            let changes = live.then(|| Changes::of(&worker.dir)).flatten();
            worker.read(&on_event);
            if let Some(changes) = changes {
                worker.follow(changes, &on_event);
            }
        });
        listing
    }

    fn read(&self, on_event: &dyn Fn(ListEvent)) {
        let fail = |error| on_event(ListEvent::Failed { error });
        if !self.dir.is_absolute() {
            return fail(SfeError::new(ErrorCode::Invalid, "Đường dẫn phải đầy đủ, ví dụ C:\\Users."));
        }
        if let Some((archive, inner)) = self.archive() {
            let items = match crate::archive::list(archive, inner) {
                Ok(items) => items,
                Err(e) => return fail(e),
            };
            let mut batch = items.into_iter().map(Entry::zipped).collect();
            let (version, total) = self.append(&mut batch);
            return on_event(ListEvent::Done { version, total });
        }
        let found = match std::fs::read_dir(&self.dir) {
            Ok(found) => found,
            Err(e) => return fail(SfeError::from_io(&e)),
        };
        let mut batch = Vec::new();
        let mut read = 0;
        for item in found {
            if self.cancelled.load(Atomic::Relaxed) {
                return;
            }
            let item = match item {
                Ok(item) => item,
                Err(e) => return fail(SfeError::from_io(&e)),
            };
            if let Some(entry) = Entry::read(&item) {
                batch.push(entry);
                read += 1;
            }
            if PROGRESS_AT.contains(&read) && !batch.is_empty() {
                let (version, total) = self.append(&mut batch);
                on_event(ListEvent::Progress { version, total });
            }
        }
        let (version, total) = self.append(&mut batch);
        if !self.cancelled.load(Atomic::Relaxed) {
            on_event(ListEvent::Done { version, total });
        }
    }

    /// Đọc lại mỗi khi thư mục đổi, tới khi phiên đóng.
    fn follow(&self, mut changes: Changes, on_event: &dyn Fn(ListEvent)) {
        let mut pause = SETTLE;
        while !self.cancelled.load(Atomic::Relaxed) {
            match changes.wait(POLL) {
                None => return,
                Some(false) => continue,
                Some(true) => {}
            }
            std::thread::sleep(pause);
            let started = Instant::now();
            if let Some((version, total)) = self.refresh() {
                on_event(ListEvent::Changed { version, total });
            }
            // Thư mục lớn đổi liên tục thì đọc lại thưa đi.
            pause = SETTLE.max(started.elapsed() * 5);
        }
    }

    /// So lại với đĩa. Mục còn thì giữ nguyên `id`. `None` khi không có gì khác.
    fn refresh(&self) -> Option<(u64, u32)> {
        let found: Vec<Entry> = std::fs::read_dir(&self.dir)
            .ok()?
            .filter_map(|item| Entry::read(&item.ok()?))
            .collect();
        let mut state = self.lock();
        let known: HashMap<OsString, usize> =
            state.entries.iter().enumerate().map(|(i, e)| (e.name.clone(), i)).collect();
        let mut seen = vec![false; state.entries.len()];
        let mut changed = false;
        for entry in found {
            match known.get(&entry.name) {
                Some(&i) => {
                    seen[i] = true;
                    let old = &mut state.entries[i];
                    let same = !old.gone
                        && (old.kind, old.size, old.modified_ms, old.hidden, old.system, old.sync)
                            == (entry.kind, entry.size, entry.modified_ms, entry.hidden, entry.system, entry.sync);
                    changed |= !same;
                    *old = entry;
                }
                None => {
                    changed = true;
                    state.entries.push(entry);
                }
            }
        }
        for (i, seen) in seen.into_iter().enumerate() {
            if !seen && !state.entries[i].gone {
                state.entries[i].gone = true;
                changed = true;
            }
        }
        if !changed {
            return None;
        }
        state.reorder();
        Some((state.version, state.order.len() as u32))
    }

    fn append(&self, batch: &mut Vec<Entry>) -> (u64, u32) {
        let mut state = self.lock();
        state.entries.append(batch);
        state.reorder();
        (state.version, state.order.len() as u32)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    pub fn page(&self, start: u32, len: u32) -> Page {
        let state = self.lock();
        let rows = state
            .order
            .iter()
            .skip(start as usize)
            .take(len.min(PAGE_MAX) as usize)
            .map(|&id| state.row(id, self.synced))
            .collect();
        Page { version: state.version, total: state.order.len() as u32, rows, groups: state.groups.clone() }
    }

    /// Các file chưa đọc thuộc tính, hoặc đã sửa từ lúc đọc: tên, giờ sửa và đường dẫn.
    pub fn missing_properties(&self) -> Vec<(String, i64, PathBuf)> {
        let state = self.lock();
        state
            .entries
            .iter()
            .filter(|e| !e.gone && e.kind == Kind::File)
            .map(|e| (e.name.to_string_lossy().into_owned(), e.modified_ms, exact(&self.dir.join(&e.name))))
            .filter(|(name, modified, _)| state.properties.get(name).is_none_or(|(at, _)| at != modified))
            .collect()
    }

    pub fn add_properties(&self, read: impl IntoIterator<Item = (String, i64, Properties)>) {
        self.lock().properties.extend(read.into_iter().map(|(name, at, properties)| (name, (at, properties))));
    }

    pub fn set_view(&self, view: View) -> u64 {
        let mut state = self.lock();
        state.view = view;
        state.reorder();
        state.version
    }

    /// File ZIP và đường dẫn bên trong, khi đang xem trong ZIP.
    pub fn archive(&self) -> Option<&(PathBuf, String)> {
        self.archive.get_or_init(|| crate::archive::split(&self.dir)).as_ref()
    }

    /// Thư mục đang đọc.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path_of(&self, id: u32) -> Option<PathBuf> {
        self.lock().entries.get(id as usize).map(|e| exact(&self.dir.join(&e.name)))
    }

    /// `id` của các mục mang đúng những tên này, để chọn lại sau khi đọc lại thư mục.
    pub fn ids_of(&self, names: &[String]) -> Vec<u32> {
        let wanted: HashSet<&str> = names.iter().map(String::as_str).collect();
        let state = self.lock();
        let found = state.entries.iter().enumerate().filter(|(_, e)| !e.gone && wanted.contains(e.name.to_string_lossy().as_ref()));
        found.map(|(id, _)| id as u32).collect()
    }

    pub fn ids_in(&self, start: u32, end: u32) -> Vec<u32> {
        let state = self.lock();
        let start = start as usize;
        if start > end as usize || start >= state.order.len() {
            return Vec::new();
        }
        let end = (end as usize).min(state.order.len() - 1);
        state.order[start..=end].to_vec()
    }

    pub fn visible(&self, ids: &[u32]) -> Vec<u32> {
        let state = self.lock();
        ids.iter().copied().filter(|&id| state.shown.get(id as usize).copied().unwrap_or(false)).collect()
    }

    pub fn names_of(&self, ids: &[u32]) -> Vec<String> {
        let state = self.lock();
        ids.iter()
            .filter_map(|&id| state.entries.get(id as usize).map(|e| e.name.to_string_lossy().into_owned()))
            .collect()
    }

    /// Vị trí của mục đầu tiên có tên bắt đầu bằng `prefix`, tìm vòng từ `from`.
    pub fn find_prefix(&self, prefix: &str, from: u32) -> Option<u32> {
        let prefix = fold(prefix);
        let state = self.lock();
        let len = state.order.len();
        (0..len)
            .map(|step| (from as usize + step) % len)
            .find(|&at| state.entries[state.order[at] as usize].folded.starts_with(&prefix))
            .map(|at| at as u32)
    }

    /// Tổng dung lượng; `None` khi có thư mục vì chưa biết nó nặng bao nhiêu.
    pub fn size_of(&self, ids: &[u32]) -> Option<u64> {
        let state = self.lock();
        ids.iter()
            .map(|&id| state.entries.get(id as usize).filter(|e| e.kind == Kind::File).map(|e| e.size))
            .sum()
    }

    /// Các `ids` theo thứ tự đang hiện trên bảng.
    pub fn in_order(&self, ids: &[u32]) -> Vec<u32> {
        let wanted: HashSet<u32> = ids.iter().copied().collect();
        self.lock().order.iter().copied().filter(|id| wanted.contains(id)).collect()
    }

    /// Phiên đã đóng: việc làm thêm cho nó nên dừng.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Atomic::Relaxed)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Atomic::Relaxed);
    }
}

fn in_onedrive(dir: &Path) -> bool {
    std::env::var_os("OneDrive").is_some_and(|root| {
        let mut parts = dir.components();
        Path::new(&root).components().all(|r| parts.next().is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(r.as_os_str())))
    })
}

/// Đổi "/" thành "\" vì shell của Windows chỉ nhận dấu sau. "C:" nghĩa là thư mục
/// hiện hành của ổ C, người dùng thì muốn gốc ổ.
pub(crate) fn normalize(dir: &Path) -> PathBuf {
    let wide: Vec<u16> = dir
        .as_os_str()
        .encode_wide()
        .map(|c| if c == u16::from(b'/') { u16::from(b'\\') } else { c })
        .collect();
    let mut path = OsString::from_wide(&wide);
    if wide.len() == 2 && wide[1] == u16::from(b':') {
        path.push("\\");
    }
    PathBuf::from(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_state_follows_the_cloud_attributes() {
        assert_eq!(sync_state(ATTR_PINNED), SyncState::Pinned);
        assert_eq!(sync_state(crate::attributes::ATTR_RECALL_ON_DATA_ACCESS), SyncState::Cloud);
        assert_eq!(sync_state(0), SyncState::Local);
    }
}
