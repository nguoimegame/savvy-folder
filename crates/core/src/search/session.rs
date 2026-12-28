//! Phiên tìm kiếm: giữ câu tìm và kết quả, tự cập nhật khi cây có thêm hoặc đổi.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::Query;
use super::index::{Index, NameKeys, folder_of};
use crate::error::{ErrorCode, SfeError};
use crate::listing::{Kind, PAGE_MAX, Page, Row, SortKey};
use crate::space::scan::{self, State, lock};
use crate::space::tree::{CLOUD, DIR, Tree};
use crate::space::{Space, SpaceEvent};

/// Số nút thêm vào chỉ mục mỗi lần giữ khóa của cây: khoảng vài mili giây.
const STEP: usize = 16_384;
/// Hai lượt tự cập nhật cách nhau ít nhất chừng này; lúc mới mở thì ngắn hơn, để kết quả đầu ra sớm.
const PAUSE_MIN: Duration = Duration::from_millis(30);
const PAUSE_MAX: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchView {
    pub query: String,
    pub key: SortKey,
    pub desc: bool,
    pub show_hidden: bool,
}

impl SearchView {
    /// Lỗi nếu câu tìm viết sai.
    pub fn check(&self) -> Result<(), SfeError> {
        parse(&self.query).map(drop)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Reading,
    Done,
    Stopped,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SearchEvent {
    Status {
        /// Đổi khi danh sách hoặc nội dung các dòng có thể đã đổi.
        version: u64,
        /// Số kết quả đang hiện.
        total: u32,
        /// Số mục khớp đang bị ẩn.
        hidden: u32,
        /// Số mục đã đọc trong thư mục đang tìm.
        read: u64,
        unreadable: u32,
        phase: Phase,
        /// Kết quả có thể đã cũ.
        stale: bool,
        finished_ms: Option<i64>,
    },
    Failed {
        error: SfeError,
    },
}

/// Kết quả của một câu tìm trên phần cây đã có trong chỉ mục.
#[derive(Default)]
struct Results {
    query: Query,
    /// `Index::epoch` lúc tìm.
    epoch: u64,
    /// Đã xét mọi `id` nhỏ hơn số này.
    upto: u32,
    /// Các mục khớp, `id` tăng dần: không ẩn, và ẩn.
    matched: (Vec<u32>, Vec<u32>),
    show_hidden: bool,
    /// Các mục đang hiện, theo thứ tự hiển thị.
    order: Vec<u32>,
}

struct Shared {
    view: SearchView,
    query: Query,
    /// Tăng mỗi lần đổi `view`; lượt tính cho `view` cũ thì bỏ.
    generation: u64,
    /// `generation` của `results`.
    computed: u64,
    results: Arc<Results>,
    version: u64,
    event: Option<SearchEvent>,
}

/// Việc đang chờ luồng riêng.
#[derive(Default)]
struct Wake {
    dirty: bool,
    /// Đọc xong, dừng hoặc lỗi: không chờ hết quãng nghỉ.
    urgent: bool,
    closed: bool,
}

/// Người gọi phải gọi `close` khi xong: luồng riêng giữ bản sao của phiên này.
///
/// Thứ tự khóa: chỉ mục của `Space`, trạng thái của `Space`, rồi `shared`. `speaking` được lấy
/// khi không giữ khóa nào khác.
pub struct Search {
    space: Arc<Space>,
    scope: u32,
    shared: Mutex<Shared>,
    wake: Mutex<Wake>,
    woken: Condvar,
    /// Giữ khi phát sự kiện, để sự kiện cũ không đến sau sự kiện mới. `true` là đã đóng.
    speaking: Mutex<bool>,
    on_event: Box<dyn Fn(SearchEvent) + Send + Sync>,
}

fn parse(text: &str) -> Result<Query, SfeError> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    Query::parse(text, now)
}

impl Search {
    /// Tìm trong nút `scope` của `space`, thay người nghe đang có của `space`. Câu tìm sai cú pháp
    /// thì coi như trống; `set_view` mới báo lỗi. Trong `on_event` không được gọi `close`.
    pub fn open(
        space: Arc<Space>,
        scope: u32,
        view: SearchView,
        on_event: impl Fn(SearchEvent) + Send + Sync + 'static,
    ) -> Arc<Search> {
        let search = Search::detached(space, scope, view, on_event);
        let listener = Arc::downgrade(&search);
        search.space.subscribe(move |event| {
            if let Some(search) = listener.upgrade() {
                search.space_changed(&event);
            }
        });
        search
    }

    /// Như `open`, nhưng không nghe `space`: người gọi phải chuyển mọi sự kiện của nó cho
    /// `space_changed`.
    pub fn detached(
        space: Arc<Space>,
        scope: u32,
        view: SearchView,
        on_event: impl Fn(SearchEvent) + Send + Sync + 'static,
    ) -> Arc<Search> {
        let search = Arc::new(Search {
            space,
            scope,
            shared: Mutex::new(Shared {
                query: parse(&view.query).unwrap_or_default(),
                view,
                generation: 0,
                computed: 0,
                results: Arc::default(),
                version: 0,
                event: None,
            }),
            wake: Mutex::new(Wake { dirty: true, ..Wake::default() }),
            woken: Condvar::new(),
            speaking: Mutex::new(false),
            on_event: Box::new(on_event),
        });
        let worker = search.clone();
        std::thread::spawn(move || worker.work());
        search
    }

    /// Cây có sự kiện mới. Chỉ đánh thức luồng riêng, nên gọi được trong người nghe của `Space`.
    pub fn space_changed(&self, event: &SpaceEvent) {
        self.wake(!matches!(event, SpaceEvent::Progress { .. } | SpaceEvent::Changed { .. }));
    }

    /// Tính và phát lại trạng thái ngay.
    pub fn refresh(&self) {
        self.wake(true);
    }

    fn wake(&self, urgent: bool) {
        let mut wake = lock(&self.wake);
        wake.dirty = true;
        wake.urgent |= urgent;
        self.woken.notify_all();
    }

    fn closed(&self) -> bool {
        lock(&self.wake).closed
    }

    /// Chờ tới khi có việc và đã qua `ready`; `false` nếu phiên đã đóng.
    fn wait(&self, ready: Instant) -> bool {
        let mut wake = lock(&self.wake);
        loop {
            if wake.closed {
                return false;
            }
            let left = ready.saturating_duration_since(Instant::now());
            if wake.dirty && (wake.urgent || left.is_zero()) {
                (wake.dirty, wake.urgent) = (false, false);
                return true;
            }
            // Chưa có việc thì chờ bao lâu cũng được.
            let left = if wake.dirty { left } else { Duration::from_secs(3_600) };
            wake = self.woken.wait_timeout(wake, left).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
        }
    }

    fn work(&self) {
        let opened = Instant::now();
        let mut ready = opened;
        while self.wait(ready) {
            let start = Instant::now();
            self.catch_up();
            self.compute();
            self.speak();
            // Câu khớp hàng triệu mục thì mỗi lượt lâu hơn; nghỉ lâu hơn để không làm chậm việc đọc.
            let pause = opened.elapsed().clamp(PAUSE_MIN, PAUSE_MAX).max(start.elapsed() * 4);
            self.prepare_order();
            ready = Instant::now() + pause;
        }
    }

    /// Đánh dấu lại chỉ mục nếu nó đang theo thư mục khác, hoặc cây đã đổi chứ không chỉ thêm nút.
    fn sync(&self, index: &mut Index, state: &State) {
        let reading = matches!(state.phase, scan::Phase::Scanning);
        if index.epoch() == 0 || index.scope() != self.scope || (!reading && index.tree_version != state.version) {
            index.mark(&state.tree, self.scope);
            index.tree_version = state.version;
        }
    }

    /// Đưa các nút mới của cây vào chỉ mục.
    fn catch_up(&self) {
        while !self.closed() {
            let mut index = lock(&self.space.index);
            let state = self.space.lock();
            self.sync(&mut index, &state);
            if index.extend(&state.tree, STEP) == 0 {
                return;
            }
        }
    }

    /// Tìm lại theo `view` hiện tại, dùng tiếp kết quả cũ nếu được.
    fn compute(&self) {
        let (view, query, generation, base) = {
            let shared = lock(&self.shared);
            (shared.view.clone(), shared.query.clone(), shared.generation, shared.results.clone())
        };
        let mut index = lock(&self.space.index);
        let state = self.space.lock();
        self.sync(&mut index, &state);
        let tree = &state.tree;

        let mut matched = Default::default();
        let mut from = 0;
        let same = query == base.query;
        // Câu trống không có kết quả nào để lọc tiếp.
        if base.epoch == index.epoch() && (same || !base.query.is_empty() && query.narrows(&base.query)) {
            from = base.upto;
            matched = if same {
                base.matched.clone()
            } else {
                // Lọc trong nhóm nào thì vẫn ở nhóm đó.
                let (shown, _) = index.search(tree, &query, 0, Some(&base.matched.0));
                let (_, hidden) = index.search(tree, &query, 0, Some(&base.matched.1));
                (shown, hidden)
            };
        }
        let (shown, hidden) = index.search(tree, &query, from, None);
        matched.0.extend(shown);
        matched.1.extend(hidden);

        let ids = if view.show_hidden { merge(&matched.0, &matched.1) } else { matched.0.clone() };
        let sorting = index.sort(tree, ids, view.key, view.desc);
        let mut results = Results {
            query,
            epoch: index.epoch(),
            upto: index.len() as u32,
            matched,
            show_hidden: view.show_hidden,
            order: Vec::new(),
        };
        let (read, unreadable) = (index.inside(), index.unreadable(tree));
        let phase = match &state.phase {
            scan::Phase::Failed(error) => Err(error.clone()),
            _ if tree.node(self.scope).is_none() => {
                Err(SfeError::new(ErrorCode::NotFound, "Không tìm thấy thư mục hoặc file."))
            }
            scan::Phase::Stopped => Ok(Phase::Stopped),
            // Còn mục chưa vào chỉ mục thì kết quả chưa đủ.
            scan::Phase::Done if index.len() == tree.len() => Ok(Phase::Done),
            _ => Ok(Phase::Reading),
        };
        let (stale, finished_ms) = (state.stale, state.finished_ms);
        drop(state);
        drop(index);
        results.order = sorting.finish();

        let mut shared = lock(&self.shared);
        let old = &shared.results;
        let outdated = shared.computed == generation && (results.epoch, results.upto) < (old.epoch, old.upto);
        if shared.generation != generation || outdated {
            return;
        }
        if shared.version == 0 || old.epoch != results.epoch || old.order != results.order {
            shared.version += 1;
        }
        shared.event = Some(match phase {
            Err(error) => SearchEvent::Failed { error },
            Ok(phase) => SearchEvent::Status {
                version: shared.version,
                total: results.order.len() as u32,
                hidden: if view.show_hidden { 0 } else { results.matched.1.len() as u32 },
                read,
                unreadable,
                phase,
                stale,
                finished_ms,
            },
        });
        shared.computed = generation;
        shared.results = Arc::new(results);
    }

    /// Phát trạng thái mới nhất, nếu chưa phát.
    fn speak(&self) {
        let closed = lock(&self.speaking);
        let event = lock(&self.shared).event.take();
        if let Some(event) = event.filter(|_| !*closed) {
            (self.on_event)(event);
        }
    }

    /// Đọc xong thì sắp xếp sẵn mọi tên, để câu khớp hàng triệu mục cũng ra ngay.
    fn prepare_order(&self) {
        let wanted = || {
            let index = lock(&self.space.index);
            index.wants_name_order() && self.space.is_complete()
        };
        if !wanted() {
            return;
        }
        let mut keys = NameKeys::default();
        loop {
            if self.closed() {
                return;
            }
            let state = self.space.lock();
            if keys.extend(&state.tree, STEP) == 0 {
                break;
            }
        }
        let order = keys.into_order();
        lock(&self.space.index).set_name_order(order);
    }

    /// Đổi câu tìm hoặc cách hiện; trả về phiên bản mới. Câu tìm sai thì giữ nguyên mọi thứ.
    pub fn set_view(&self, view: SearchView) -> Result<u64, SfeError> {
        let query = parse(&view.query)?;
        {
            let mut shared = lock(&self.shared);
            (shared.view, shared.query) = (view, query);
            shared.generation += 1;
        }
        if !self.closed() {
            self.compute();
            self.speak();
        }
        Ok(lock(&self.shared).version)
    }

    fn results(&self) -> (u64, Arc<Results>) {
        let shared = lock(&self.shared);
        (shared.version, shared.results.clone())
    }

    pub fn page(&self, start: u32, len: u32) -> Page {
        let (version, results) = self.results();
        let state = self.space.lock();
        let ids = results.order.iter().skip(start as usize).take(len.min(PAGE_MAX) as usize);
        let rows = ids.map(|&id| row(&state.tree, self.scope, id)).collect();
        Page { version, total: results.order.len() as u32, rows, groups: Vec::new() }
    }

    pub fn ids_in(&self, start: u32, end: u32) -> Vec<u32> {
        let (_, results) = self.results();
        let end = (end as usize).saturating_add(1).min(results.order.len());
        results.order.get(start as usize..end).unwrap_or_default().to_vec()
    }

    /// Những mục còn tồn tại và đang có trong kết quả.
    pub fn visible(&self, ids: &[u32]) -> Vec<u32> {
        let (_, results) = self.results();
        let state = self.space.lock();
        let shown = |id: &u32| {
            results.matched.0.binary_search(id).is_ok()
                || results.show_hidden && results.matched.1.binary_search(id).is_ok()
        };
        ids.iter().copied().filter(|id| shown(id) && state.tree.node(*id).is_some()).collect()
    }

    pub fn names_of(&self, ids: &[u32]) -> Vec<String> {
        let state = self.space.lock();
        let alive = ids.iter().filter(|&&id| state.tree.node(id).is_some());
        alive.map(|&id| String::from_utf16_lossy(state.tree.name(id))).collect()
    }

    pub fn path_of(&self, id: u32) -> Option<PathBuf> {
        self.space.path_of(id)
    }

    pub fn space(&self) -> &Arc<Space> {
        &self.space
    }

    /// Dừng luồng riêng; khi hàm này trả về thì không còn sự kiện nào nữa. Không đụng tới `Space`.
    pub fn close(&self) {
        lock(&self.wake).closed = true;
        self.woken.notify_all();
        *lock(&self.speaking) = true;
    }
}

/// Trộn hai dãy tăng dần.
fn merge(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let mut a = a.iter().copied().peekable();
    for &id in b {
        while let Some(before) = a.next_if(|&other| other < id) {
            out.push(before);
        }
        out.push(id);
    }
    out.extend(a);
    out
}

/// Mục vừa bị xóa vẫn có dòng của nó cho tới lượt tìm kế tiếp, để các dòng khác không lệch chỗ.
fn row(tree: &Tree, scope: u32, id: u32) -> Row {
    let node = tree.any_node(id);
    let folder = node.flags & DIR != 0;
    let name = OsString::from_wide(tree.name(id));
    let ext = if folder { None } else { Path::new(&name).extension() };
    Row {
        sync: None,
        id,
        ext: ext.map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default(),
        name: name.to_string_lossy().into_owned(),
        kind: if folder { Kind::Folder } else { Kind::File },
        size: (!folder).then(|| tree.full_size(id)),
        modified_ms: node.modified_ms,
        created_ms: 0,
        cloud_only: node.flags & CLOUD != 0,
        folder: Some(folder_of(tree, scope, id)),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn a_lost_change_marks_the_results_as_old() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("ke.txt"), "x").unwrap();
        let space = Space::open(d.path(), |_| {});
        let (tx, rx) = mpsc::channel();
        let view = SearchView { query: "ke".into(), ..SearchView::default() };
        let search = Search::open(space.clone(), 0, view, move |e| {
            let _ = tx.send(e);
        });
        let until = |wanted: &dyn Fn(&SearchEvent) -> bool| {
            while !wanted(&rx.recv_timeout(Duration::from_secs(5)).expect("không có sự kiện")) {}
        };
        until(&|e| matches!(e, SearchEvent::Status { phase: Phase::Done, stale: false, .. }));
        space.emit(|state| {
            state.stale = true;
            Some(SpaceEvent::Stale)
        });
        until(&|e| matches!(e, SearchEvent::Status { phase: Phase::Done, stale: true, total: 1, .. }));
        search.close();
        space.suspend();
    }

    #[test]
    fn merging_keeps_ids_in_order() {
        assert_eq!(merge(&[1, 4, 9], &[2, 3, 10]), [1, 2, 3, 4, 9, 10]);
        assert_eq!(merge(&[], &[5]), [5]);
        assert_eq!(merge(&[5], &[]), [5]);
    }

    /// Đổi câu tìm trong lúc luồng riêng đang tính: kết quả cuối luôn ứng với câu cuối.
    #[test]
    fn the_last_query_wins() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..200 {
            std::fs::write(d.path().join(format!("{} {i}.txt", if i % 2 == 0 { "ke" } else { "bao" })), "").unwrap();
        }
        let space = Space::open(d.path(), |_| {});
        let search = Search::open(space.clone(), 0, SearchView::default(), |_| {});
        while !space.is_complete() || lock(&space.index).len() < 201 {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::scope(|scope| {
            for text in ["ke", "bao", "ke 1", "txt"] {
                let search = &search;
                scope.spawn(move || {
                    for _ in 0..50 {
                        search.wake(true);
                        search.set_view(SearchView { query: text.into(), ..SearchView::default() }).unwrap();
                    }
                });
            }
        });
        search.set_view(SearchView { query: "bao".into(), ..SearchView::default() }).unwrap();
        let page = search.page(0, 500);
        assert_eq!(page.total, 100);
        assert!(page.rows.iter().all(|row| row.name.starts_with("bao")));
        search.close();
        space.suspend();
    }
}
