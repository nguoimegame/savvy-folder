use std::cmp::Ordering;
use std::collections::HashSet;
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as Atomic};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use crate::error::{ErrorCode, SfeError};
use crate::path::exact;
use crate::text::{fold, sort_key};
use crate::win::{ATTR_DIRECTORY, ATTR_HIDDEN, unix_ms};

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
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct View {
    pub key: SortKey,
    pub desc: bool,
    pub filter: String,
    pub show_hidden: bool,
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
    pub cloud_only: bool,
    /// Thư mục chứa, tính từ thư mục đang tìm. `None` khi đang duyệt một thư mục.
    pub folder: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub version: u64,
    pub total: u32,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ListEvent {
    Progress { version: u64, total: u32 },
    Done { version: u64, total: u32 },
    Failed { error: SfeError },
}

const ATTR_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
/// Số mục đã đọc khi phát kết quả tạm.
const PROGRESS_AT: [usize; 3] = [256, 2_048, 16_384];
pub(crate) const PAGE_MAX: u32 = 500;

pub fn is_cloud_only(attributes: u32) -> bool {
    attributes & ATTR_RECALL_ON_DATA_ACCESS != 0
}

struct Entry {
    name: OsString,
    ext: String,
    folded: String,
    sort_key: Box<[u8]>,
    kind: Kind,
    size: u64,
    modified_ms: i64,
    hidden: bool,
    cloud_only: bool,
}

impl Entry {
    fn read(found: &std::fs::DirEntry) -> Option<Self> {
        // Trên Windows, metadata lấy từ kết quả liệt kê nên không tốn thêm lời gọi.
        let meta = found.metadata().ok()?;
        let attributes = meta.file_attributes();
        let kind = if attributes & ATTR_DIRECTORY != 0 { Kind::Folder } else { Kind::File };
        let name = found.file_name();
        let wide: Vec<u16> = name.encode_wide().collect();
        let ext = match kind {
            Kind::File => Path::new(&name)
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default(),
            Kind::Folder => String::new(),
        };
        Some(Self {
            ext,
            folded: fold(&name.to_string_lossy()),
            sort_key: sort_key(&wide),
            kind,
            size: meta.file_size(),
            modified_ms: unix_ms(meta.last_write_time()),
            hidden: attributes & ATTR_HIDDEN != 0,
            cloud_only: is_cloud_only(attributes),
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
    version: u64,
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
                let keep = (view.show_hidden || !e.hidden) && (needle.is_empty() || e.folded.contains(&needle));
                shown[i as usize] = keep;
                keep
            })
            .collect();
        order.sort_unstable_by(|&a, &b| {
            let (x, y) = (&entries[a as usize], &entries[b as usize]);
            let folders_first = (x.kind == Kind::File).cmp(&(y.kind == Kind::File));
            if folders_first != Ordering::Equal {
                return folders_first;
            }
            let by_name = || x.sort_key.cmp(&y.sort_key).then_with(|| x.name.cmp(&y.name));
            let ordering = match view.key {
                SortKey::Name => by_name(),
                SortKey::Modified => x.modified_ms.cmp(&y.modified_ms).then_with(by_name),
                SortKey::Size if x.kind == Kind::File => x.size.cmp(&y.size).then_with(by_name),
                SortKey::Size => by_name(),
            };
            if view.desc { ordering.reverse() } else { ordering }
        });
        self.order = order;
        self.shown = shown;
        self.version += 1;
    }

    fn row(&self, id: u32) -> Row {
        let e = &self.entries[id as usize];
        Row {
            id,
            name: e.name.to_string_lossy().into_owned(),
            ext: e.ext.clone(),
            kind: e.kind,
            size: (e.kind == Kind::File).then_some(e.size),
            modified_ms: e.modified_ms,
            cloud_only: e.cloud_only,
            folder: None,
        }
    }
}

/// Nội dung một thư mục đang mở. Giao diện chỉ xin từng đoạn qua `page`.
pub struct Listing {
    dir: PathBuf,
    state: Mutex<State>,
    cancelled: AtomicBool,
}

impl Listing {
    pub fn open(dir: &Path, view: View, on_event: impl Fn(ListEvent) + Send + 'static) -> Arc<Listing> {
        let listing = Arc::new(Listing {
            dir: normalize(dir),
            state: Mutex::new(State { view, ..State::default() }),
            cancelled: AtomicBool::new(false),
        });
        let worker = listing.clone();
        std::thread::spawn(move || worker.read(&on_event));
        listing
    }

    fn read(&self, on_event: &dyn Fn(ListEvent)) {
        let fail = |error| on_event(ListEvent::Failed { error });
        if !self.dir.is_absolute() {
            return fail(SfeError::new(ErrorCode::Invalid, "Đường dẫn phải đầy đủ, ví dụ C:\\Users."));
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

    fn append(&self, batch: &mut Vec<Entry>) -> (u64, u32) {
        let mut state = self.lock();
        state.entries.append(batch);
        state.reorder();
        (state.version, state.order.len() as u32)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn page(&self, start: u32, len: u32) -> Page {
        let state = self.lock();
        let rows = state
            .order
            .iter()
            .skip(start as usize)
            .take(len.min(PAGE_MAX) as usize)
            .map(|&id| state.row(id))
            .collect();
        Page { version: state.version, total: state.order.len() as u32, rows }
    }

    pub fn set_view(&self, view: View) -> u64 {
        let mut state = self.lock();
        state.view = view;
        state.reorder();
        state.version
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
        let found = state.entries.iter().enumerate().filter(|(_, e)| wanted.contains(e.name.to_string_lossy().as_ref()));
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

    pub fn cancel(&self) {
        self.cancelled.store(true, Atomic::Relaxed);
    }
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
