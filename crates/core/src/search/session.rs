//! Search session: holds the query and results, updating automatically as the tree grows or
//! changes.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::Query;
use super::index::{Index, NameKeys, folder_of};
use crate::clock::now_ms;
use crate::error::{ErrorCode, SfeError};
use crate::listing::{Kind, PAGE_MAX, Page, Row, SortKey};
use crate::space::scan::{self, State};
use crate::sync::lock;
use crate::space::tree::{CLOUD, DIR, Tree};
use crate::space::{Space, SpaceEvent};
use crate::text::extension;

/// Number of nodes added to the index per tree lock acquisition: takes a few milliseconds.
const STEP: usize = 16_384;
/// Minimum interval between automatic updates; shorter right after opening so initial results
/// appear quickly.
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
    /// Error if the search query has a syntax error.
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
        /// Changes whenever the list or row contents may have changed.
        version: u64,
        /// Number of currently visible results.
        total: u32,
        /// Number of matching items that are hidden.
        hidden: u32,
        /// Number of items read in the search folder.
        read: u64,
        unreadable: u32,
        phase: Phase,
        /// Results may be outdated.
        stale: bool,
        finished_ms: Option<i64>,
    },
    Failed {
        error: SfeError,
    },
}

/// Results of a query on the portion of the tree currently in the index.
#[derive(Default)]
struct Results {
    query: Query,
    /// `Index::epoch` at search time.
    epoch: u64,
    /// Already evaluated all `id`s below this value.
    upto: u32,
    /// Matching items in ascending `id` order: visible and hidden.
    matched: (Vec<u32>, Vec<u32>),
    show_hidden: bool,
    /// Currently visible items in display order.
    order: Vec<u32>,
}

struct Shared {
    view: SearchView,
    query: Query,
    /// Incremented on every `view` change; work for older `view`s is discarded.
    generation: u64,
    /// `generation` of `results`.
    computed: u64,
    results: Arc<Results>,
    version: u64,
    event: Option<SearchEvent>,
}

/// Pending work for the worker thread.
#[derive(Default)]
struct Wake {
    dirty: bool,
    /// Read finished, stopped, or errored: do not wait out the cooldown.
    urgent: bool,
    closed: bool,
}

/// The caller must call `close` when done: the worker thread holds a clone of this session.
///
/// Lock order: `Space`'s index, `Space`'s state, then `shared`. `speaking` is acquired while
/// holding no other locks.
pub struct Search {
    space: Arc<Space>,
    scope: u32,
    shared: Mutex<Shared>,
    wake: Mutex<Wake>,
    woken: Condvar,
    /// Held while emitting events so older events cannot arrive after newer ones. `true` means closed.
    speaking: Mutex<bool>,
    on_event: Box<dyn Fn(SearchEvent) + Send + Sync>,
}

fn parse(text: &str) -> Result<Query, SfeError> {
    let now = now_ms();
    Query::parse(text, now)
}

impl Search {
    /// Searches inside `scope` of `space`, replacing `space`'s current listener. A malformed query is
    /// treated as empty; only `set_view` reports errors. Must not call `close` from `on_event`.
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

    /// Like `open`, but does not listen to `space`: the caller must forward all of its events to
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

    /// Tree emitted a new event. Only wakes the worker thread, so safe to call from `Space`'s listener.
    pub fn space_changed(&self, event: &SpaceEvent) {
        self.wake(!matches!(event, SpaceEvent::Progress { .. } | SpaceEvent::Changed { .. }));
    }

    /// Recomputes and emits the status immediately.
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

    /// Waits until there is work and `ready` has passed; returns `false` if the session is closed.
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
            // With no work pending, waiting indefinitely is fine.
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
            // Queries matching millions of items take longer per pass; sleep longer to avoid slowing reads.
            let pause = opened.elapsed().clamp(PAUSE_MIN, PAUSE_MAX).max(start.elapsed() * 4);
            self.prepare_order();
            ready = Instant::now() + pause;
        }
    }

    /// Re-marks the index if it tracks a different folder, or if the tree changed beyond appending
    /// nodes.
    fn sync(&self, index: &mut Index, state: &State) {
        let reading = matches!(state.phase, scan::Phase::Scanning);
        if index.epoch() == 0 || index.scope() != self.scope || (!reading && index.tree_version != state.version) {
            index.mark(&state.tree, self.scope);
            index.tree_version = state.version;
        }
    }

    /// Adds new tree nodes into the index.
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

    /// Re-runs the search for the current `view`, reusing previous results when possible.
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
        // An empty query has no results to filter further.
        if base.epoch == index.epoch() && (same || !base.query.is_empty() && query.narrows(&base.query)) {
            from = base.upto;
            matched = if same {
                base.matched.clone()
            } else {
                // Filtering within a group keeps items in that same group.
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
            // Results are incomplete while some items are not yet in the index.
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

    /// Emits the latest status if not already emitted.
    fn speak(&self) {
        let closed = lock(&self.speaking);
        let event = lock(&self.shared).event.take();
        if let Some(event) = event.filter(|_| !*closed) {
            (self.on_event)(event);
        }
    }

    /// Once reading finishes, pre-sort all names so even queries matching millions of items return
    /// immediately.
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

    /// Changes the query or display options; returns the new revision. Invalid queries leave
    /// everything unchanged.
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

    /// Items that still exist and are present in the results.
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

    /// Stops the worker thread; no more events are emitted after this returns. Does not touch `Space`.
    pub fn close(&self) {
        lock(&self.wake).closed = true;
        self.woken.notify_all();
        *lock(&self.speaking) = true;
    }
}

/// Merges two ascending sequences.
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

/// A just-deleted item keeps its row until the next search pass so other rows do not shift.
fn row(tree: &Tree, scope: u32, id: u32) -> Row {
    let node = tree.any_node(id);
    let folder = node.flags & DIR != 0;
    let name = OsString::from_wide(tree.name(id));
    let ext = if folder { String::new() } else { extension(&name) };
    Row {
        sync: None,
        id,
        ext,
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

    /// Changing the query while the worker thread is running: final results always match the last
    /// query.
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
