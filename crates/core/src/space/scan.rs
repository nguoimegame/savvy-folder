//! Scans a folder and all levels beneath it using a few low-priority threads.

use std::collections::VecDeque;
use std::fs::DirEntry;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as Atomic};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::tree::{CLOUD, DIR, HIDDEN, LINK, ROOT, SpaceRow, Tree};
use super::watch::Event;
use crate::attributes::{ATTR_DIRECTORY, ATTR_HIDDEN, is_cloud_only};
use crate::clock::{now_ms, unix_ms};
use crate::error::{ErrorCode, SfeError};
use crate::listing::normalize;
use crate::path::{exact, plain};
use crate::search::index::Index;
use crate::sync::lock;
use crate::win::{lower_thread_priority, same_name_ignoring_case};

const PROGRESS_EVERY: Duration = Duration::from_millis(250);
const MAX_THREADS: usize = 8;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SpaceEvent {
    Progress { version: u64, files: u64, bytes: u64 },
    Done { version: u64, files: u64, bytes: u64, unreadable: u32 },
    Stopped { version: u64, files: u64, bytes: u64, unreadable: u32 },
    Changed { version: u64, files: u64, bytes: u64, unreadable: u32, ids: Vec<u32> },
    Stale,
    Failed { error: SfeError },
}

pub(crate) enum Phase {
    Scanning,
    Done,
    Stopped,
    Failed(SfeError),
}

pub(crate) struct State {
    pub(crate) tree: Tree,
    /// Incremented on every tree change.
    pub(crate) version: u64,
    pub(crate) phase: Phase,
    /// Whether `Stale` has been emitted.
    pub(crate) stale: bool,
    pub(crate) finished_ms: Option<i64>,
    /// Timestamp of the last `Progress` event.
    progressed: Option<Instant>,
}

impl State {
    /// Version, file count, byte count.
    pub(crate) fn totals(&self) -> (u64, u64, u64) {
        let (bytes, files) = self.tree.totals();
        (self.version, u64::from(files), bytes)
    }

    /// Current state as an event.
    pub(crate) fn event(&self) -> SpaceEvent {
        let (version, files, bytes) = self.totals();
        let unreadable = self.tree.unreadable();
        match &self.phase {
            Phase::Scanning => SpaceEvent::Progress { version, files, bytes },
            Phase::Done => SpaceEvent::Done { version, files, bytes, unreadable },
            Phase::Stopped => SpaceEvent::Stopped { version, files, bytes, unreadable },
            Phase::Failed(error) => SpaceEvent::Failed { error: error.clone() },
        }
    }
}

/// Folders queued to read, FIFO.
struct Queue {
    dirs: VecDeque<u32>,
    /// Number of threads currently reading; while non-zero, new folders may still be discovered.
    busy: usize,
    closed: bool,
    /// Watcher startup not yet finished; scan threads wait so no changes are missed.
    held: bool,
}

#[derive(Default)]
struct Threads {
    scan: Vec<JoinHandle<()>>,
    watch: Option<JoinHandle<()>>,
}

type Listener = Box<dyn Fn(SpaceEvent) + Send + Sync>;

/// A newly read item, not yet in the tree.
pub(super) struct Found {
    pub(super) name: Vec<u16>,
    pub(super) dir: bool,
    /// `tree::ATTRIBUTES` flags.
    pub(super) attributes: u8,
    /// File length, even when the file is online-only.
    pub(super) size: u64,
    pub(super) modified_ms: i64,
}

impl Found {
    /// Junctions and symlinks carry the `LINK` flag and are not traversed. Other reparse points,
    /// such as OneDrive folders, remain normal folders.
    fn read(entry: &DirEntry) -> Option<Self> {
        // On Windows, metadata comes from the directory listing so no extra syscall is needed.
        let meta = entry.metadata().ok()?;
        let attributes = meta.file_attributes();
        let dir = attributes & ATTR_DIRECTORY != 0;
        let flag = |on: bool, flag: u8| if on { flag } else { 0 };
        Some(Self {
            name: entry.file_name().encode_wide().collect(),
            dir,
            attributes: flag(meta.file_type().is_symlink(), LINK)
                | flag(attributes & ATTR_HIDDEN != 0, HIDDEN)
                | flag(!dir && is_cloud_only(attributes), CLOUD),
            size: if dir { 0 } else { meta.file_size() },
            modified_ms: unix_ms(meta.last_write_time()),
        })
    }

    pub(super) fn flags(&self) -> u8 {
        if self.dir { DIR | self.attributes } else { self.attributes }
    }

    /// Subfolder to read next.
    pub(super) fn enters(&self) -> bool {
        self.dir && self.attributes & LINK == 0
    }
}

/// Items in a folder, plus an error if reading failed or was incomplete. `None` if `cancelled`
/// was set mid-read.
pub(super) fn list(dir: &Path, cancelled: &AtomicBool) -> Option<(Vec<Found>, Option<std::io::Error>)> {
    let mut found = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => return Some((found, Some(e))),
    };
    for entry in entries {
        if cancelled.load(Atomic::Relaxed) {
            return None;
        }
        match entry {
            Ok(entry) => found.extend(Found::read(&entry)),
            Err(e) => return Some((found, Some(e))),
        }
    }
    Some((found, None))
}

/// Size tree of a folder, updated automatically as files change.
///
/// The listener is invoked on a background thread, one event at a time; it must not call `stop`,
/// `subscribe`, `suspend`, or `resume`.
pub struct Space {
    /// Root path, without `\\?\`.
    pub(super) root: PathBuf,
    /// Identity of the root when scanning started, kept across every `resume`: the tree only
    /// matches that folder, not another folder placed at the same path. `None` if the drive does not
    /// report it.
    pub(super) home: OnceLock<Option<[u32; 3]>>,
    state: Mutex<State>,
    /// Name index for search; empty until the first search. Acquired before `state`.
    pub(crate) index: Mutex<Index>,
    /// Acquired before `state` so events arrive in order.
    listener: Mutex<Listener>,
    queue: Mutex<Queue>,
    ready: Condvar,
    cancelled: AtomicBool,
    /// So `resume` can hand a clone to the watcher thread.
    me: Weak<Space>,
    /// Acquired before all other locks; scan and watcher threads never acquire it.
    threads: Mutex<Threads>,
    /// Tells the watcher thread to exit.
    pub(super) halt: AtomicBool,
    /// Wakes the watcher thread when the scan finishes, it must exit, or `requests` has items.
    pub(super) signal: Event,
    /// Nodes to re-read as requested by `refresh`.
    pub(super) requests: Mutex<Vec<u32>>,
}

/// Path as the user sees it: "\" separators, without `\\?\`.
fn tidy(path: &Path) -> PathBuf {
    let path = normalize(path);
    let short = plain(&path);
    // Stripping the prefix from `\\?\Volume{…}` leaves it no longer a valid path.
    if short.is_absolute() { short } else { path }
}

fn same_part(a: Component, b: Component) -> bool {
    let wide = |c: Component| c.as_os_str().encode_wide().collect::<Vec<u16>>();
    same_name_ignoring_case(&wide(a), &wide(b))
}

impl Space {
    /// Opens, watches, and scans `root` on background threads. Dropping the `Arc` does not stop
    /// those threads because they hold their own clones: call `suspend`.
    pub fn open(root: &Path, on_event: impl Fn(SpaceEvent) + Send + Sync + 'static) -> Arc<Space> {
        let space = Arc::new_cyclic(|me| Space { me: me.clone(), ..Space::new(root, Box::new(on_event)) });
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        let mut threads = lock(&space.threads);
        space.start_watching(&mut threads);
        for _ in 0..(cores / 2).clamp(1, MAX_THREADS) {
            let worker = space.clone();
            threads.scan.push(std::thread::spawn(move || worker.work()));
        }
        drop(threads);
        space
    }

    /// Unscanned tree: the queue initially holds only the root folder.
    fn new(root: &Path, on_event: Listener) -> Space {
        let root = tidy(root);
        let name: Vec<u16> = root.file_name().unwrap_or(root.as_os_str()).encode_wide().collect();
        Space {
            state: Mutex::new(State {
                tree: Tree::new(&name),
                version: 0,
                phase: Phase::Scanning,
                stale: false,
                finished_ms: None,
                progressed: None,
            }),
            index: Mutex::new(Index::new()),
            listener: Mutex::new(on_event),
            queue: Mutex::new(Queue { dirs: VecDeque::from([ROOT]), busy: 0, closed: false, held: false }),
            ready: Condvar::new(),
            cancelled: AtomicBool::new(false),
            me: Weak::new(),
            threads: Mutex::default(),
            halt: AtomicBool::new(false),
            signal: Event::new(false),
            requests: Mutex::default(),
            home: OnceLock::new(),
            root,
        }
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// Invokes `make` while holding the listener lock so its state change and event emission cannot
    /// be interleaved by another thread.
    pub(crate) fn emit(&self, make: impl FnOnce(&mut State) -> Option<SpaceEvent>) {
        let listener = lock(&self.listener);
        let event = make(&mut self.lock());
        if let Some(event) = event {
            listener(event);
        }
    }

    /// Finishes the scan and emits the new state; no-op if already finished.
    fn end(&self, change: impl FnOnce(&mut State)) {
        self.emit(|state| {
            if !matches!(state.phase, Phase::Scanning) {
                return None;
            }
            change(state);
            Some(state.event())
        });
        self.signal.set();
    }

    /// Replaces the previous listener and immediately reports the current state to the new one,
    /// including `Stale` if the tree is outdated.
    pub fn subscribe(&self, on_event: impl Fn(SpaceEvent) + Send + Sync + 'static) {
        let mut listener = lock(&self.listener);
        *listener = Box::new(on_event);
        let (event, stale) = {
            let state = self.lock();
            (state.event(), state.stale && matches!(state.phase, Phase::Done))
        };
        listener(event);
        if stale {
            listener(SpaceEvent::Stale);
        }
    }

    /// Node for this path, if it lies within the scanned portion.
    pub fn find(&self, path: &Path) -> Option<u32> {
        let path = tidy(path);
        let mut parts = path.components();
        for own in self.root.components() {
            if !same_part(own, parts.next()?) {
                return None;
            }
        }
        let state = self.lock();
        // If the root cannot be read, there is nothing to reuse.
        if matches!(state.phase, Phase::Failed(_)) {
            return None;
        }
        parts.try_fold(ROOT, |at, part| match part {
            Component::Normal(name) => state.tree.child(at, &name.encode_wide().collect::<Vec<u16>>()),
            _ => None,
        })
    }

    /// Like `find`, but only if the tree is still usable to open `path`:
    ///
    /// - The root is still the same scanned folder.
    /// - A stopped tree is only reused for the root itself. Scanning is breadth-first, so
    ///   subfolders are often unread or have only their top level read, and a stopped tree is no
    ///   longer watched.
    ///
    /// Queries disk, so it may block.
    pub fn reusable(&self, path: &Path) -> Option<u32> {
        let focus = self.find(path)?;
        if focus != ROOT && matches!(self.lock().phase, Phase::Stopped) {
            return None;
        }
        self.missing_root().is_none().then_some(focus)
    }

    pub fn row(&self, id: u32) -> Option<SpaceRow> {
        self.lock().tree.row(id)
    }

    pub fn path_of(&self, id: u32) -> Option<PathBuf> {
        let path = self.lock().tree.path(&self.root, id)?;
        Some(exact(&path))
    }

    /// Root folder of the tree.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Folder sizes for future comparison; only when fully scanned, since partial sizes skew
    /// comparisons.
    pub fn folder_sizes(&self, least: u64) -> Option<std::collections::BTreeMap<String, u64>> {
        let state = self.lock();
        matches!(state.phase, Phase::Done).then(|| state.tree.folder_sizes(least))
    }

    /// Space per file extension beneath `id`; `None` if that folder is gone.
    pub fn ext_totals(&self, id: u32) -> Option<Vec<super::ExtTotal>> {
        let state = self.lock();
        state.tree.node(id)?;
        Some(state.tree.ext_totals(id))
    }

    /// Fully scanned, neither stopped nor failed.
    pub fn is_complete(&self) -> bool {
        matches!(self.lock().phase, Phase::Done)
    }

    /// Completion timestamp (Unix milliseconds).
    pub fn finished_ms(&self) -> Option<i64> {
        self.lock().finished_ms
    }

    /// Stops scanning and keeps what was scanned so far. No-op if the scan already finished. The
    /// watcher thread stays alive to serve `refresh` until `suspend` is called.
    pub fn stop(&self) {
        self.close();
        self.end(|state| {
            state.phase = Phase::Stopped;
            state.tree.shrink();
        });
    }

    /// Stops scanning and watching, waiting for threads to exit. No further events fire after this
    /// returns. An in-progress scan is treated as `stop`.
    pub fn suspend(&self) {
        let mut threads = lock(&self.threads);
        self.halt.store(true, Atomic::Relaxed);
        self.signal.set();
        self.stop();
        let watch = threads.watch.take();
        for thread in threads.scan.drain(..).chain(watch) {
            // A panicked thread has also exited.
            let _ = thread.join();
        }
    }

    /// Resumes watching a fully scanned tree after `suspend`. Changes after this returns are
    /// guaranteed to be seen; changes while suspended are not, unless the root itself was removed
    /// or replaced, in which case `Failed` is emitted. No-op if the tree did not finish scanning or
    /// is already being watched.
    pub fn resume(&self) {
        let mut threads = lock(&self.threads);
        if !self.is_complete() || threads.watch.as_ref().is_some_and(|t| !t.is_finished()) {
            return;
        }
        self.start_watching(&mut threads);
        let mut queue = lock(&self.queue);
        while queue.held {
            queue = self.wait(queue);
        }
    }

    /// Starts the watcher thread. Caller holds the `threads` lock, and any prior thread has exited.
    fn start_watching(&self, threads: &mut Threads) {
        let Some(space) = self.me.upgrade() else { return };
        self.halt.store(false, Atomic::Relaxed);
        lock(&self.queue).held = true;
        threads.watch = Some(std::thread::spawn(move || space.watch()));
    }

    /// Watching has started, or is known to be unavailable: let scan threads proceed.
    pub(super) fn release(&self) {
        lock(&self.queue).held = false;
        self.ready.notify_all();
    }

    fn wait<'a>(&self, queue: MutexGuard<'a, Queue>) -> MutexGuard<'a, Queue> {
        self.ready.wait(queue).unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Drops queued folders and lets all scan threads exit.
    ///
    /// `cancelled` must be set while holding the queue lock after closing it: a thread seeing it
    /// aborts the folder it is reading, and if the queue were still open it would think work is
    /// finished and report `Done` for a partial tree.
    fn close(&self) {
        let mut queue = lock(&self.queue);
        queue.closed = true;
        self.cancelled.store(true, Atomic::Relaxed);
        queue.dirs = VecDeque::new();
        self.ready.notify_all();
    }

    fn work(&self) {
        lower_thread_priority();
        while let Some(id) = self.next() {
            let subdirs = self.read(id);
            let mut queue = lock(&self.queue);
            queue.busy -= 1;
            if !queue.closed {
                queue.dirs.extend(subdirs);
            }
            let finished = !queue.closed && queue.busy == 0 && queue.dirs.is_empty();
            drop(queue);
            self.ready.notify_all();
            if finished {
                self.finish();
            }
        }
    }

    /// Next folder to scan; `None` when no work remains.
    fn next(&self) -> Option<u32> {
        let mut queue = lock(&self.queue);
        loop {
            if queue.closed {
                return None;
            }
            if queue.held {
                queue = self.wait(queue);
                continue;
            }
            if let Some(id) = queue.dirs.pop_front() {
                queue.busy += 1;
                return Some(id);
            }
            if queue.busy == 0 {
                return None;
            }
            queue = self.wait(queue);
        }
    }

    fn finish(&self) {
        self.end(|state| {
            state.phase = Phase::Done;
            state.finished_ms = Some(now_ms());
            state.tree.shrink();
        });
    }

    fn fail(&self, error: SfeError) {
        self.close();
        self.end(|state| state.phase = Phase::Failed(error));
    }

    /// Reads one folder into the tree and returns its subfolders. Does not hold the tree lock while
    /// reading disk.
    fn read(&self, id: u32) -> Vec<u32> {
        let Some(dir) = self.path_of(id) else { return Vec::new() };
        if id == ROOT && !dir.is_absolute() {
            self.fail(SfeError::new(ErrorCode::Invalid, "Đường dẫn phải đầy đủ, ví dụ C:\\Users."));
            return Vec::new();
        }
        let Some((found, error)) = list(&dir, &self.cancelled) else { return Vec::new() };
        // A root error fails the whole scan; a subfolder error marks it and continues scanning.
        if id == ROOT {
            if let Some(e) = &error {
                self.fail(SfeError::from_io(e));
                return Vec::new();
            }
        }
        let root_modified = (id == ROOT).then(|| std::fs::metadata(&dir).ok()).flatten();

        let mut subdirs = Vec::new();
        let due = {
            let mut state = self.lock();
            // Once stopped, the tree stays frozen.
            if !matches!(state.phase, Phase::Scanning) {
                return Vec::new();
            }
            if let Some(meta) = root_modified {
                state.tree.set_modified(ROOT, unix_ms(meta.last_write_time()));
            }
            for item in found {
                let child = state.tree.add(id, &item.name, item.flags(), item.size, item.modified_ms);
                if item.enters() {
                    subdirs.push(child);
                }
            }
            if error.is_some() {
                state.tree.set_unreadable(id, true);
            }
            state.version += 1;
            let due = state.progressed.is_none_or(|at| at.elapsed() >= PROGRESS_EVERY);
            if due {
                state.progressed = Some(Instant::now());
            }
            due
        };
        // Emit before enqueueing subfolders so the first `Progress` cannot be overtaken by `Done`.
        if due {
            self.emit(|state| matches!(state.phase, Phase::Scanning).then(|| state.event()));
        }
        subdirs
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    /// Tree with no scan threads, for setting up test scenarios manually.
    fn idle() -> Space {
        Space::new(Path::new(r"C:\x"), Box::new(|_| {}))
    }

    #[test]
    fn cancel_is_not_seen_before_the_queue_closes() {
        let space = Arc::new(idle());
        // Hold the queue lock so `stop` cannot close it.
        let queue = lock(&space.queue);
        let stopper = std::thread::spawn({
            let space = space.clone();
            move || space.stop()
        });
        let until = Instant::now() + Duration::from_millis(200);
        while Instant::now() < until {
            assert!(!space.cancelled.load(Atomic::Relaxed), "luồng quét thấy lệnh dừng khi hàng đợi còn mở");
            std::thread::yield_now();
        }
        drop(queue);
        stopper.join().unwrap();
        assert!(space.cancelled.load(Atomic::Relaxed));
        assert!(lock(&space.queue).closed);
    }

    fn wait_for(rx: &mpsc::Receiver<SpaceEvent>, wanted: impl Fn(&SpaceEvent) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !wanted(&rx.recv_timeout(deadline.saturating_duration_since(Instant::now())).expect("không có sự kiện")) {}
    }

    fn command(program: &str, args: &[&str], paths: &[&Path]) {
        let done = std::process::Command::new(program).args(args).args(paths).output().unwrap();
        assert!(done.status.success(), "{done:?}");
    }

    /// Flags of this item in the root folder, even when it is a link.
    fn flags(space: &Space, name: &str) -> Option<u8> {
        let state = space.lock();
        let name: Vec<u16> = name.encode_utf16().collect();
        let id = state.tree.all_children(ROOT).find(|&id| state.tree.name(id) == name)?;
        state.tree.node(id).map(|n| n.flags)
    }

    #[test]
    fn links_and_hidden_items_are_remembered() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(r"real\inner")).unwrap();
        std::fs::write(d.path().join(r"real\1.bin"), [0; 10]).unwrap();
        std::fs::write(d.path().join("secret.txt"), "x").unwrap();
        command("attrib", &["+h"], &[&d.path().join("secret.txt")]);
        let link = d.path().join("link");
        command("cmd", &["/c", "mklink", "/J"], &[&link, &d.path().join("real")]);

        let (tx, rx) = mpsc::channel();
        let space = Space::open(d.path(), move |e| {
            let _ = tx.send(e);
        });
        wait_for(&rx, |e| matches!(e, SpaceEvent::Done { files: 2, bytes: 11, .. }));
        assert_eq!(flags(&space, "link"), Some(DIR | LINK));
        assert_eq!(flags(&space, "secret.txt"), Some(HIDDEN));
        assert_eq!(flags(&space, "real"), Some(DIR));
        // Opening a path through a link must do a fresh read because the tree holds nothing under it.
        assert!(space.find(&link).is_none() && space.find(&link.join("inner")).is_none());

        // On-demand refresh must not traverse into links either.
        let link_id = {
            let state = space.lock();
            state.tree.all_children(ROOT).find(|&id| state.tree.node(id).unwrap().flags & LINK != 0).unwrap()
        };
        space.refresh(link_id);
        std::fs::write(d.path().join("new.txt"), "x").unwrap();
        wait_for(&rx, |e| matches!(e, SpaceEvent::Changed { files: 3, bytes: 12, .. }));
        assert_eq!(space.lock().tree.all_children(link_id).count(), 0);
        assert_eq!(flags(&space, "link"), Some(DIR | LINK));

        // Changing the hidden attribute also counts as a change.
        command("attrib", &["-h"], &[&d.path().join("secret.txt")]);
        wait_for(&rx, |e| matches!(e, SpaceEvent::Changed { .. }) && flags(&space, "secret.txt") == Some(0));
        command("attrib", &["+h"], &[&d.path().join("real")]);
        wait_for(&rx, |e| matches!(e, SpaceEvent::Changed { .. }) && flags(&space, "real") == Some(DIR | HIDDEN));
        std::fs::remove_dir(&link).unwrap();
        wait_for(&rx, |e| matches!(e, SpaceEvent::Changed { .. }) && flags(&space, "link").is_none());
        space.suspend();
    }

    #[test]
    fn stopping_returns_spare_memory() {
        let space = idle();
        for _ in 0..100 {
            space.lock().tree.add(ROOT, &[u16::from(b'a')], 0, 1, 0);
        }
        assert!(space.lock().tree.spare() > 0);
        space.stop();
        assert_eq!(space.lock().tree.spare(), 0);
    }

    #[test]
    fn stopped_carries_the_unreadable_count() {
        let space = idle();
        space.lock().tree.set_unreadable(ROOT, true);
        let (tx, rx) = mpsc::channel();
        space.subscribe(move |e| {
            let _ = tx.send(e);
        });
        space.stop();
        let event = rx.try_iter().last().unwrap();
        assert!(matches!(event, SpaceEvent::Stopped { unreadable: 1, .. }), "{event:?}");
    }

    #[test]
    fn subscribe_during_a_scan_reports_progress() {
        // No scan threads are running, so the scan is guaranteed to be incomplete.
        let space = Space::new(Path::new(r"C:\x"), Box::new(|_| {}));
        let (tx, rx) = mpsc::channel();
        space.subscribe(move |e| {
            let _ = tx.send(e);
        });
        let event = rx.try_recv().unwrap();
        assert!(matches!(event, SpaceEvent::Progress { version: 0, files: 0, bytes: 0 }), "{event:?}");
    }

    /// Watched tree without scan threads: the test calls `finish` manually.
    fn watched(root: &Path) -> (Arc<Space>, mpsc::Receiver<SpaceEvent>) {
        let (tx, rx) = mpsc::channel();
        let on_event: Listener = Box::new(move |e| {
            let _ = tx.send(e);
        });
        let space = Arc::new_cyclic(|me| Space { me: me.clone(), ..Space::new(root, on_event) });
        space.start_watching(&mut lock(&space.threads));
        let mut queue = lock(&space.queue);
        while queue.held {
            queue = space.wait(queue);
        }
        drop(queue);
        (space, rx)
    }

    const WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn too_many_changed_folders_make_the_map_stale() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..2_300 {
            std::fs::create_dir(d.path().join(format!("{i}"))).unwrap();
        }
        let (space, rx) = watched(d.path());
        for i in 0..2_300 {
            std::fs::write(d.path().join(format!(r"{i}\f")), b"x").unwrap();
        }
        assert!(rx.recv_timeout(Duration::from_millis(700)).is_err(), "chưa quét xong thì chưa báo gì");
        space.finish();
        assert!(matches!(rx.recv_timeout(WAIT).unwrap(), SpaceEvent::Done { .. }));
        assert!(matches!(rx.recv_timeout(WAIT).unwrap(), SpaceEvent::Stale));

        // New listener is also notified that the tree is stale.
        let (tx, rx) = mpsc::channel();
        space.subscribe(move |e| {
            let _ = tx.send(e);
        });
        assert!(matches!(rx.try_recv().unwrap(), SpaceEvent::Done { .. }));
        assert!(matches!(rx.try_recv().unwrap(), SpaceEvent::Stale));

        // No longer watching, but still re-reads on demand.
        space.refresh(ROOT);
        let event = rx.recv_timeout(WAIT).unwrap();
        assert!(matches!(event, SpaceEvent::Changed { files: 2_300, .. }), "{event:?}");
        space.suspend();
    }

    #[test]
    fn a_root_that_cannot_be_watched_is_stale_after_the_scan() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("f");
        std::fs::write(&file, b"x").unwrap();
        // `ReadDirectoryChangesW` rejects a file, mimicking a drive that does not support watching.
        let (space, rx) = watched(&file);
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
        space.finish();
        assert!(matches!(rx.recv_timeout(WAIT).unwrap(), SpaceEvent::Done { .. }));
        assert!(matches!(rx.recv_timeout(WAIT).unwrap(), SpaceEvent::Stale));
        space.suspend();
        assert_eq!(Arc::strong_count(&space), 1);
    }

    fn write(path: PathBuf, len: usize) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![0u8; len]).unwrap();
    }

    #[test]
    fn a_folder_swapped_during_the_scan_is_read_again() {
        let d = tempfile::tempdir().unwrap();
        write(d.path().join(r"app\old.bin"), 1000);
        write(d.path().join(r"app.new\new.bin"), 5);
        let (space, rx) = watched(d.path());
        for id in space.read(ROOT) {
            space.read(id);
        }
        std::fs::rename(d.path().join("app"), d.path().join("app.bak")).unwrap();
        std::fs::rename(d.path().join("app.new"), d.path().join("app")).unwrap();
        space.finish();
        let last = loop {
            match rx.recv_timeout(WAIT).unwrap() {
                SpaceEvent::Changed { files, bytes, .. } => break (bytes, files),
                SpaceEvent::Progress { .. } | SpaceEvent::Done { .. } => {}
                event => panic!("{event:?}"),
            }
        };
        assert_eq!(last, (1005, 2));
        assert!(space.find(&d.path().join(r"app\new.bin")).is_some());
        space.suspend();
    }

    #[test]
    fn a_stopped_map_still_drops_deleted_items() {
        let d = tempfile::tempdir().unwrap();
        write(d.path().join(r"to\f.bin"), 1000);
        write(d.path().join(r"chưa đọc\f.bin"), 50);
        write(d.path().join("g.bin"), 5);
        let (space, rx) = watched(d.path());
        space.read(ROOT);
        let (big, unread) = (space.find(&d.path().join("to")).unwrap(), space.find(&d.path().join("chưa đọc")).unwrap());
        space.read(big);
        space.stop();
        while !matches!(rx.recv_timeout(WAIT).unwrap(), SpaceEvent::Stopped { bytes: 1005, .. }) {}

        std::fs::remove_dir_all(d.path().join("to")).unwrap();
        write(d.path().join("g.bin"), 6);
        write(d.path().join("mới.bin"), 1);
        assert!(rx.recv_timeout(Duration::from_secs(1)).is_err(), "đã dừng thì không tự cập nhật");
        space.refresh(big);
        let event = rx.recv_timeout(WAIT).unwrap();
        assert!(matches!(event, SpaceEvent::Changed { bytes: 6, files: 1, .. }), "{event:?}");
        assert!(space.row(big).is_none());

        // User clicked Stop: do not continue scanning unread folders.
        space.refresh(unread);
        assert!(rx.recv_timeout(Duration::from_secs(1)).is_err());
        assert_eq!(space.row(unread).unwrap().size, 0);
        space.suspend();
        assert_eq!(Arc::strong_count(&space), 1);
    }

    #[test]
    fn an_interrupted_refresh_is_kept_for_later() {
        let d = tempfile::tempdir().unwrap();
        write(d.path().join("f"), 1);
        // No watcher thread: the test invokes its work directly.
        let space = Space::new(d.path(), Box::new(|_| {}));
        space.finish();
        space.refresh(ROOT);
        space.halt.store(true, Atomic::Relaxed);
        assert!(!space.catch_up(Default::default()));
        assert_eq!(*lock(&space.requests), [ROOT]);
        space.halt.store(false, Atomic::Relaxed);
        assert!(space.catch_up(Default::default()));
        assert!(lock(&space.requests).is_empty());
        assert_eq!(space.row(ROOT).unwrap().size, 1);
    }
}
