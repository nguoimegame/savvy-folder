//! Space map commands. `Spaces` holds at most one tree.
//!
//! Every open and close command gets a sequence number on arrival, so slow commands cannot
//! override later clicks. `subscribe`, `resume`, and `suspend` may block (e.g., disconnected
//! network drive), so they run on a dedicated thread via `Kept::settle`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use sfe_core::clock::now_ms;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::growth::{self, Growth, Snapshot};
use sfe_core::settings::data_dir;
use sfe_core::path::exact;
use sfe_core::space::{ExtTotal, Space, SpaceEvent, SpaceRow, TileMap, TileRequest};
use sfe_shell::{LoadedMenu, MenuOutcome, ShellHost};
use sfe_core::sync::lock;
use tauri::ipc::{Channel, CommandArg, CommandItem, Invoke, InvokeError};
use tauri::{Manager, State, Wry};

use crate::sessions::{Sessions, not_found, refuse_ambiguous};
use crate::support::{blocking, on_shell};

/// Keep a completed tree for this long after switching back to List view.
pub const KEEP: Duration = Duration::from_secs(5 * 60);

type Listener = Box<dyn Fn(SpaceEvent) + Send + Sync>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub(crate) session: u32,
    /// Node corresponding to the opened folder.
    pub(crate) focus: u32,
    /// Scan completion timestamp (Unix milliseconds); `None` if still scanning.
    scanned_ms: Option<i64>,
    /// Watching paused at least once since scanning, so changes may have been missed.
    pub(crate) gap: bool,
}

/// A tree paired with its desired state.
struct Kept {
    space: Arc<Space>,
    /// In Space map view: keep watching. Otherwise `suspend`.
    watching: AtomicBool,
    /// New listener not yet handed off to the tree.
    listener: Mutex<Option<Listener>>,
    gate: Mutex<()>,
}

impl Kept {
    /// Reconciles the tree to its desired state. Calls are serialized and read the latest target
    /// state, so execution order across threads doesn't matter.
    fn settle(&self) {
        let _gate = lock(&self.gate);
        let listener = lock(&self.listener).take();
        if let Some(listener) = listener {
            self.space.subscribe(listener);
        }
        if self.watching.load(SeqCst) {
            self.space.resume();
        } else {
            // Must be called before dropping the tree: dropping `Arc` does not stop its threads.
            self.space.suspend();
        }
    }
}

struct Held {
    tree: Arc<Kept>,
    session: u32,
    /// Sequence number of the close command; `None` while in Space map view.
    closed: Option<u32>,
    gap: bool,
}

pub struct Spaces {
    keep: Duration,
    /// Sequence number of the most recent open or close command.
    latest: AtomicU32,
    /// Sequence number of the open command whose listener still receives events; 0 means none.
    live: Arc<AtomicU32>,
    /// Never call a blocking `Space` method while holding this lock: `space_close` acquires it on
    /// the main thread.
    current: Mutex<Option<Held>>,
}

pub(crate) fn closed_error() -> SfeError {
    SfeError::new(ErrorCode::NotFound, "Bản đồ này đã đóng.")
}

impl Spaces {
    pub fn new(keep: Duration) -> Arc<Self> {
        Arc::new(Self { keep, latest: AtomicU32::new(0), live: Arc::default(), current: Mutex::default() })
    }

    /// Allocates a sequence number for a command. Must be called immediately in user-click order.
    pub fn arrive(&self) -> u32 {
        self.latest.fetch_add(1, SeqCst) + 1
    }

    /// Opens the space map for `path`: reuses the kept tree if possible, otherwise scans anew.
    /// `order` comes from `arrive`; if a newer command arrived, does nothing and returns an error.
    /// May block on the tree lock and disk I/O.
    pub fn open(
        &self,
        order: u32,
        path: &Path,
        force: bool,
        on_event: impl Fn(SpaceEvent) + Send + Sync + 'static,
    ) -> Result<Opened, SfeError> {
        let live = self.live.clone();
        let listener = move |event| {
            if live.load(SeqCst) == order {
                on_event(event);
            }
        };
        let held = if force { None } else { lock(&self.current).as_ref().map(|h| (h.tree.clone(), h.closed)) };
        // `is_complete` and `reusable` wait on the tree lock (may be computing tiles) and disk I/O, so
        // don't hold `current`.
        let reusable = held.and_then(|(tree, closed)| {
            // A closed incomplete tree is about to be discarded.
            if closed.is_some() && !tree.space.is_complete() {
                return None;
            }
            let focus = tree.space.reusable(path)?;
            Some((focus, tree.space.finished_ms(), tree))
        });

        let mut current = lock(&self.current);
        if self.latest.load(SeqCst) != order {
            return Err(closed_error());
        }
        self.live.store(order, SeqCst);
        if let (Some((focus, scanned_ms, tree)), Some(held)) = (reusable, current.as_mut()) {
            if Arc::ptr_eq(&held.tree, &tree) {
                held.closed = None;
                *lock(&tree.listener) = Some(Box::new(listener));
                tree.watching.store(true, SeqCst);
                std::thread::spawn(move || tree.settle());
                return Ok(Opened { session: held.session, focus, scanned_ms, gap: held.gap });
            }
        }
        if let Some(Held { tree, .. }) = current.take() {
            tree.watching.store(false, SeqCst);
            std::thread::spawn(move || tree.settle());
        }
        let tree = Arc::new(Kept {
            space: Space::open(path, listener),
            watching: AtomicBool::new(true),
            listener: Mutex::default(),
            gate: Mutex::default(),
        });
        *current = Some(Held { tree, session: order, closed: None, gap: false });
        Ok(Opened { session: order, focus: 0, scanned_ms: None, gap: false })
    }

    pub fn get(&self, session: u32) -> Result<Arc<Space>, SfeError> {
        let current = lock(&self.current);
        let held = current.as_ref().filter(|h| h.session == session);
        held.map(|h| h.tree.space.clone()).ok_or_else(closed_error)
    }

    /// Back to List view: stops scanning and watching. Drops incomplete trees immediately; keeps
    /// completed trees for `keep`. Non-blocking.
    pub fn close(self: &Arc<Self>) {
        self.close_at(self.arrive());
    }

    /// Like `close`, but only if no command arrived after open `opened`: otherwise the tree belongs
    /// to that newer command. Call on the sequencing thread.
    pub fn close_own(self: &Arc<Self>, opened: u32) {
        if self.latest.compare_exchange(opened, opened + 1, SeqCst, SeqCst).is_ok() {
            self.close_at(opened + 1);
        }
    }

    fn close_at(self: &Arc<Self>, order: u32) {
        let mut current = lock(&self.current);
        self.live.store(0, SeqCst);
        let Some(held) = current.as_mut().filter(|h| h.closed.is_none()) else { return };
        held.closed = Some(order);
        held.gap = true;
        let tree = held.tree.clone();
        tree.watching.store(false, SeqCst);
        let spaces = self.clone();
        std::thread::spawn(move || {
            tree.settle();
            let complete = tree.space.is_complete();
            // Don't hold the tree while sleeping, so it can be freed immediately if replaced.
            drop(tree);
            if complete {
                std::thread::sleep(spaces.keep);
            }
            let mut current = lock(&spaces.current);
            // Already reopened; nothing to do.
            if current.as_ref().is_some_and(|h| h.closed == Some(order)) {
                *current = None;
            }
        });
    }

    /// Tree and real path of a tile, ready to pass to Windows.
    pub(crate) fn target(&self, session: u32, id: u32) -> Result<(Arc<Space>, PathBuf), SfeError> {
        let space = self.get(session)?;
        let path = space.path_of(id).ok_or_else(not_found)?;
        refuse_ambiguous(std::slice::from_ref(&path))?;
        Ok((space, path))
    }
}

/// `space_open(path, force, onEvent)`. Bypasses `generate_handler!`: Tauri async commands parse
/// args and run on worker threads, losing click order. Called on the main thread so sequence
/// numbers match click order.
pub fn space_open(invoke: Invoke<Wry>) -> bool {
    let Invoke { message, resolver, acl } = invoke;
    let spaces = message.webview_ref().state::<Arc<Spaces>>().inner().clone();
    let order = spaces.arrive();
    resolver.respond_async(async move {
        let arg = |key| CommandItem { plugin: None, name: "space_open", key, message: &message, acl: &acl };
        let path = String::from_command(arg("path"))?;
        let force = bool::from_command(arg("force"))?;
        let on_event = Channel::<SpaceEvent>::from_command(arg("onEvent"))?;
        let path = message.webview_ref().state::<Sessions>().resolve(&path);
        let opened = blocking(move || {
            spaces.open(order, &path, force, move |event| {
                let _ = on_event.send(event);
            })
        });
        Ok::<_, InvokeError>(opened.await?)
    });
    true
}

#[tauri::command]
pub async fn space_tiles(
    spaces: State<'_, Arc<Spaces>>,
    session: u32,
    request: TileRequest,
) -> Result<TileMap, SfeError> {
    let space = spaces.get(session)?;
    blocking(move || space.tiles(&request)).await
}

#[tauri::command(async)]
pub fn space_row(spaces: State<'_, Arc<Spaces>>, session: u32, id: u32) -> Result<SpaceRow, SfeError> {
    spaces.get(session)?.row(id).ok_or_else(not_found)
}

#[tauri::command(async)]
pub fn space_path(
    spaces: State<'_, Arc<Spaces>>,
    sessions: State<'_, Sessions>,
    session: u32,
    id: u32,
) -> Result<String, SfeError> {
    let path = spaces.get(session)?.path_of(id).ok_or_else(not_found)?;
    Ok(sessions.remember(path))
}

/// Folders that grew since the previous scan, and saves this scan. `None`: scan unfinished or
/// nothing to compare against.
#[tauri::command]
pub async fn space_growth(spaces: State<'_, Arc<Spaces>>, sessions: State<'_, Sessions>, session: u32) -> Result<Option<Growth>, SfeError> {
    let space = spaces.get(session)?;
    let root = space.root().to_path_buf();
    let found = blocking(move || {
        let Some(dirs) = space.folder_sizes(growth::REMEMBERED) else { return Ok(None) };
        let now = Snapshot { taken_ms: now_ms(), dirs };
        Ok(growth::record(&data_dir(), space.root(), now))
    })
    .await?;
    // The tree may cover more than the current folder, so return full paths.
    Ok(found.map(|mut growth| {
        for item in &mut growth.items {
            let full = if item.path.is_empty() { root.clone() } else { root.join(&item.path) };
            item.path = sessions.remember(exact(&full));
        }
        growth
    }))
}

/// Space per file extension beneath a folder of the map, largest first.
#[tauri::command]
pub async fn space_types(spaces: State<'_, Arc<Spaces>>, session: u32, id: u32) -> Result<Vec<ExtTotal>, SfeError> {
    let space = spaces.get(session)?;
    blocking(move || space.ext_totals(id).map(shortened).ok_or_else(not_found)).await
}

/// Some programs give every file its own extension: past the largest ones, count the rest together
/// as having none.
fn shortened(mut totals: Vec<ExtTotal>) -> Vec<ExtTotal> {
    const KEPT: usize = 2000;
    if totals.len() > KEPT {
        let rest = totals.split_off(KEPT);
        let (size, files) = rest.iter().fold((0, 0), |sum, t| (sum.0 + t.size, sum.1 + t.files));
        totals.push(ExtTotal { ext: String::new(), size, files });
    }
    totals
}

/// Windows context menu. Refreshes the tile if the user invokes a command.
///
/// Never call for `rest` or `free` tiles: their `id` is the parent folder (or drive root), so
/// Delete in the menu would delete that entire folder. Only `id` is available here, so the UI
/// must guard this (`isItem`).
#[tauri::command]
pub async fn space_menu(
    spaces: State<'_, Arc<Spaces>>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    id: u32,
) -> Result<MenuOutcome, SfeError> {
    let spaces = spaces.inner().clone();
    on_shell(shell, move |shell| {
        let (space, path) = spaces.target(session, id)?;
        let outcome = shell.show(&[path], None)?;
        if outcome == MenuOutcome::Invoked {
            space.refresh(id);
        }
        Ok(outcome)
    })
    .await
}

/// Third-party app commands for the custom menu. Like `space_menu`, never call for `rest` or
/// `free` tiles.
#[tauri::command]
pub async fn space_menu_load(
    spaces: State<'_, Arc<Spaces>>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    id: u32,
) -> Result<LoadedMenu, SfeError> {
    let spaces = spaces.inner().clone();
    on_shell(shell, move |shell| shell.load(&[spaces.target(session, id)?.1])).await
}

/// Runs a command from the loaded menu, then refreshes the tile.
#[tauri::command]
pub async fn space_menu_run(
    spaces: State<'_, Arc<Spaces>>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    id: u32,
    token: u32,
    item: u32,
) -> Result<MenuOutcome, SfeError> {
    let spaces = spaces.inner().clone();
    on_shell(shell, move |shell| {
        let (space, _) = spaces.target(session, id)?;
        let outcome = shell.invoke(token, item)?;
        if outcome == MenuOutcome::Invoked {
            space.refresh(id);
        }
        Ok(outcome)
    })
    .await
}

#[tauri::command]
pub async fn space_properties(
    spaces: State<'_, Arc<Spaces>>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    id: u32,
) -> Result<(), SfeError> {
    let spaces = spaces.inner().clone();
    on_shell(shell, move |shell| shell.properties(&[spaces.target(session, id)?.1])).await
}

/// Opens with the default app. Like `space_menu`, never call for `rest` or `free` tiles: their
/// `id` is the parent folder.
#[tauri::command]
pub async fn space_open_item(
    spaces: State<'_, Arc<Spaces>>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    id: u32,
) -> Result<(), SfeError> {
    let spaces = spaces.inner().clone();
    on_shell(shell, move |shell| shell.open(&spaces.target(session, id)?.1)).await
}

#[tauri::command(async)]
pub fn space_stop(spaces: State<'_, Arc<Spaces>>, session: u32) -> Result<(), SfeError> {
    spaces.get(session)?.stop();
    Ok(())
}

/// Synchronous to preserve arrival order; never blocks.
#[tauri::command]
pub fn space_close(spaces: State<'_, Arc<Spaces>>) {
    spaces.close();
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
    use std::sync::Weak;
    use std::time::Instant;

    use sfe_core::error::ErrorCode;
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn many_extensions_are_cut_without_losing_bytes() {
        let all: Vec<ExtTotal> = (0..2500u64).map(|n| ExtTotal { ext: n.to_string(), size: 5000 - n, files: 1 }).collect();
        let whole: u64 = all.iter().map(|t| t.size).sum();
        let cut = shortened(all);
        assert_eq!((cut.len(), cut.iter().map(|t| t.size).sum::<u64>()), (2001, whole));
        assert_eq!((cut[2000].ext.as_str(), cut[2000].files), ("", 500));
    }

    const WAIT: Duration = Duration::from_secs(10);
    const LONG: Duration = Duration::from_secs(60);
    const SHORT: Duration = Duration::from_millis(100);
    /// Longer than one change-coalescing window (500 ms), to be sure no event arrives.
    const QUIET: Duration = Duration::from_millis(900);

    fn sample() -> TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("sub")).unwrap();
        std::fs::write(d.path().join(r"sub\f.bin"), [0; 10]).unwrap();
        d
    }

    fn open(spaces: &Arc<Spaces>, path: &Path, force: bool) -> (Opened, Receiver<SpaceEvent>) {
        let (tx, rx) = mpsc::channel();
        let order = spaces.arrive();
        let opened = spaces
            .open(order, path, force, move |e| {
                let _ = tx.send(e);
            })
            .unwrap();
        (opened, rx)
    }

    fn until(what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + WAIT;
        while !done() {
            assert!(Instant::now() < end, "chờ quá lâu: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn wait_done(rx: &Receiver<SpaceEvent>) {
        while !matches!(rx.recv_timeout(WAIT).expect("chưa quét xong"), SpaceEvent::Done { .. }) {}
    }

    /// Drains already-arrived events, then asserts no more arrive.
    fn assert_silent(rx: &Receiver<SpaceEvent>) {
        rx.try_iter().count();
        match rx.recv_timeout(QUIET) {
            Ok(event) => panic!("vẫn còn sự kiện: {event:?}"),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
        }
    }

    /// Writes new files until the listener receives `Changed`.
    fn assert_watched(dir: &Path, rx: &Receiver<SpaceEvent>) {
        let end = Instant::now() + WAIT;
        for i in 0.. {
            assert!(Instant::now() < end, "không thấy thay đổi nào");
            std::fs::write(dir.join(format!("mới-{i}")), b"x").unwrap();
            let until = Instant::now() + Duration::from_secs(1);
            while let Ok(event) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                if matches!(event, SpaceEvent::Changed { .. }) {
                    return;
                }
            }
        }
    }

    /// Tree has stopped watching: only `Spaces` and the test hold it, no background threads.
    fn suspended(space: &Arc<Space>) -> bool {
        Arc::strong_count(space) == 2
    }

    /// All tree threads have exited and no references remain.
    fn freed(space: &Weak<Space>) -> bool {
        space.strong_count() == 0
    }

    fn weak(spaces: &Spaces, session: u32) -> Weak<Space> {
        Arc::downgrade(&spaces.get(session).unwrap())
    }

    #[test]
    fn a_scanned_subfolder_reuses_the_tree() {
        let d = sample();
        let spaces = Spaces::new(LONG);
        let (first, old) = open(&spaces, d.path(), false);
        assert_eq!((first.focus, first.scanned_ms, first.gap), (0, None, false));
        wait_done(&old);

        let (second, rx) = open(&spaces, &d.path().join("sub"), false);
        assert_eq!((second.session, second.gap), (first.session, false));
        let space = spaces.get(second.session).unwrap();
        assert_eq!(space.row(second.focus).unwrap().name, "sub");
        assert!(second.scanned_ms.is_some());
        // New listener receives current state; old listener stops receiving events.
        wait_done(&rx);
        assert_watched(&d.path().join("sub"), &rx);
        assert_silent(&old);
    }

    #[test]
    fn a_folder_outside_the_tree_is_scanned_anew() {
        let (a, b) = (sample(), sample());
        let spaces = Spaces::new(LONG);
        let (first, old) = open(&spaces, a.path(), false);
        wait_done(&old);
        let tree = weak(&spaces, first.session);

        let (second, rx) = open(&spaces, b.path(), false);
        assert_ne!(second.session, first.session);
        wait_done(&rx);
        until("bỏ cây cũ", || freed(&tree));
        std::fs::write(a.path().join("mới"), b"x").unwrap();
        assert_silent(&old);
        assert_eq!(spaces.get(first.session).err().unwrap().code, ErrorCode::NotFound);
    }

    #[test]
    fn force_scans_again() {
        let d = sample();
        let spaces = Spaces::new(LONG);
        let (first, rx) = open(&spaces, d.path(), false);
        wait_done(&rx);
        let tree = weak(&spaces, first.session);
        let (second, rx) = open(&spaces, d.path(), true);
        assert_ne!(second.session, first.session);
        assert_eq!((second.scanned_ms, second.gap), (None, false));
        wait_done(&rx);
        until("bỏ cây cũ", || freed(&tree));
    }

    #[test]
    fn closing_stops_watching_and_reopening_reports_the_gap() {
        let d = sample();
        let spaces = Spaces::new(LONG);
        let (first, old) = open(&spaces, d.path(), false);
        wait_done(&old);
        let space = spaces.get(first.session).unwrap();

        spaces.close();
        until("ngừng theo dõi", || suspended(&space));
        std::fs::write(d.path().join("lúc đóng"), b"x").unwrap();
        assert_silent(&old);

        let (second, rx) = open(&spaces, d.path(), false);
        assert_eq!((second.session, second.gap), (first.session, true));
        assert!(second.scanned_ms.is_some());
        assert_watched(d.path(), &rx);
        assert_silent(&old);
        // Stays flagged as previously closed even after drilling into a subfolder.
        assert!(open(&spaces, &d.path().join("sub"), false).0.gap);
    }

    #[test]
    fn a_closed_tree_is_dropped_after_a_while() {
        let d = sample();
        let spaces = Spaces::new(SHORT);
        let (first, rx) = open(&spaces, d.path(), false);
        wait_done(&rx);
        let tree = weak(&spaces, first.session);

        spaces.close();
        until("trả RAM", || freed(&tree));
        assert!(spaces.get(first.session).is_err());
        let (second, rx) = open(&spaces, d.path(), false);
        assert_ne!(second.session, first.session);
        assert!(!second.gap);
        wait_done(&rx);
    }

    #[test]
    fn reopening_in_time_cancels_the_drop() {
        let d = sample();
        let spaces = Spaces::new(SHORT);
        let (first, rx) = open(&spaces, d.path(), false);
        wait_done(&rx);
        spaces.close();
        assert_eq!(open(&spaces, d.path(), false).0.session, first.session);
        std::thread::sleep(SHORT * 5);
        assert!(spaces.get(first.session).is_ok());
    }

    /// Opens a tree whose scan thread blocks on the first event until `Sender` is dropped.
    /// `Receiver` gets all subsequent events.
    fn open_stuck(spaces: &Arc<Spaces>, path: &Path) -> (Opened, mpsc::Sender<()>, Receiver<SpaceEvent>) {
        let (release, held) = mpsc::channel::<()>();
        let (tx, rx) = mpsc::channel();
        let held = Mutex::new(Some(held));
        let order = spaces.arrive();
        let opened = spaces
            .open(order, path, false, move |e| {
                let _ = tx.send(e);
                if let Some(held) = lock(&held).take() {
                    let _ = held.recv();
                }
            })
            .unwrap();
        rx.recv_timeout(WAIT).unwrap();
        (opened, release, rx)
    }

    /// Root was replaced by another folder with the same name, e.g., swapping a USB on the same
    /// drive letter.
    #[test]
    fn a_root_replaced_while_closed_is_scanned_anew() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("r");
        for file in [r"r\sub\cũ.bin", r"khác\sub\mới.bin"] {
            let file = d.path().join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, [0; 10]).unwrap();
        }
        let spaces = Spaces::new(LONG);
        let (first, rx) = open(&spaces, &root, false);
        wait_done(&rx);
        let space = spaces.get(first.session).unwrap();
        spaces.close();
        until("ngừng theo dõi", || suspended(&space));
        std::fs::rename(&root, d.path().join("r cũ")).unwrap();
        std::fs::rename(d.path().join("khác"), &root).unwrap();

        // Opening a subfolder must also detect that the root was replaced.
        let (second, rx) = open(&spaces, &root.join("sub"), false);
        assert_ne!(second.session, first.session);
        assert_eq!((second.scanned_ms, second.gap), (None, false));
        wait_done(&rx);
        let space = spaces.get(second.session).unwrap();
        assert!(space.find(&root.join(r"sub\mới.bin")).is_some());
        assert!(space.find(&root.join(r"sub\cũ.bin")).is_none());
    }

    /// Stops right after reading root: subfolders are named in the tree but not yet scanned.
    fn stop_after_the_root(spaces: &Arc<Spaces>, root: &Path) -> (Opened, Receiver<SpaceEvent>) {
        let (opened, release, rx) = open_stuck(spaces, root);
        let space = spaces.get(opened.session).unwrap();
        let stopping = std::thread::spawn(move || space.stop());
        // `stop` closes the queue before waiting for the listener.
        std::thread::sleep(Duration::from_millis(200));
        drop(release);
        stopping.join().unwrap();
        assert!(matches!(rx.try_iter().last(), Some(SpaceEvent::Stopped { files: 0, .. })));
        (opened, rx)
    }

    #[test]
    fn a_subfolder_of_a_stopped_tree_is_scanned_anew() {
        let d = sample();
        let spaces = Spaces::new(LONG);
        let (first, _rx) = stop_after_the_root(&spaces, d.path());
        let tree = weak(&spaces, first.session);

        // The folder where Stop was clicked keeps its partial results.
        let (same, rx) = open(&spaces, d.path(), false);
        assert_eq!(same.session, first.session);
        assert!(matches!(rx.recv_timeout(WAIT), Ok(SpaceEvent::Stopped { .. })));

        let (second, rx) = open(&spaces, &d.path().join("sub"), false);
        assert_ne!(second.session, first.session);
        wait_done(&rx);
        assert_eq!(spaces.get(second.session).unwrap().row(second.focus).unwrap().size, 10);
        until("bỏ cây đã dừng", || freed(&tree));
    }

    #[test]
    fn closing_during_a_scan_drops_the_tree() {
        let d = sample();
        let spaces = Spaces::new(LONG);
        let (first, release, rx) = open_stuck(&spaces, d.path());
        let tree = weak(&spaces, first.session);
        spaces.close();
        std::thread::sleep(Duration::from_millis(200));
        drop(release);
        until("bỏ cây quét dở", || freed(&tree));
        assert!(spaces.get(first.session).is_err());
        // Even the `Stopped` event from stopping no longer reaches the UI.
        assert_nothing_more(&rx);
    }

    #[test]
    fn reopening_right_after_closing_during_a_scan_starts_over() {
        let d = sample();
        let spaces = Spaces::new(LONG);
        let (first, release, old) = open_stuck(&spaces, d.path());
        let tree = weak(&spaces, first.session);
        spaces.close();
        let (second, rx) = open(&spaces, d.path(), false);
        assert_ne!(second.session, first.session);
        assert!(!second.gap);
        wait_done(&rx);
        drop(release);
        until("bỏ cây quét dở", || freed(&tree));
        assert!(spaces.get(second.session).is_ok());
        assert_nothing_more(&old);
    }

    #[test]
    fn leaving_a_folder_during_its_scan_silences_it() {
        let (a, b) = (sample(), sample());
        let spaces = Spaces::new(LONG);
        let (first, release, old) = open_stuck(&spaces, a.path());
        let tree = weak(&spaces, first.session);
        let (_, rx) = open(&spaces, b.path(), false);
        wait_done(&rx);
        std::thread::sleep(Duration::from_millis(200));
        drop(release);
        until("bỏ cây cũ", || freed(&tree));
        assert_nothing_more(&old);
    }

    #[test]
    fn only_the_last_of_many_opens_survives() {
        let dirs: Vec<TempDir> = (0..20).map(|_| sample()).collect();
        let spaces = Spaces::new(LONG);
        let mut opened = Vec::new();
        for d in &dirs {
            let (result, rx) = open(&spaces, d.path(), false);
            opened.push((result.session, weak(&spaces, result.session), rx));
        }
        let (last, _, rx) = opened.pop().unwrap();
        wait_done(&rx);
        assert!(spaces.get(last).is_ok());
        for (session, tree, rx) in &opened {
            assert_eq!(spaces.get(*session).err().unwrap().code, ErrorCode::NotFound);
            until("bỏ cây cũ", || freed(tree));
            assert_silent_now(rx);
        }
    }

    /// Incomplete tree was released without sending anything further to the listener.
    fn assert_nothing_more(rx: &Receiver<SpaceEvent>) {
        let event = rx.try_recv();
        assert!(matches!(event, Err(mpsc::TryRecvError::Disconnected)), "{event:?}");
    }

    /// Once the tree is released, its listener is dropped too.
    fn assert_silent_now(rx: &Receiver<SpaceEvent>) {
        rx.try_iter().count();
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
    }

    #[test]
    fn an_open_that_arrived_before_a_close_does_nothing() {
        let d = sample();
        let spaces = Spaces::new(LONG);
        let late = spaces.arrive();
        spaces.close();
        assert!(spaces.open(late, d.path(), false, |_| {}).is_err());
        assert!(lock(&spaces.current).is_none(), "không được quét sau khi đã về Danh sách");

        // Must not resume watching the kept tree either.
        let (first, rx) = open(&spaces, d.path(), false);
        wait_done(&rx);
        let space = spaces.get(first.session).unwrap();
        let late = spaces.arrive();
        spaces.close();
        until("ngừng theo dõi", || suspended(&space));
        assert!(spaces.open(late, d.path(), false, |_| {}).is_err());
        std::thread::sleep(Duration::from_millis(300));
        assert!(suspended(&space));
    }

    #[test]
    fn an_open_that_arrived_before_a_newer_open_does_nothing() {
        let (a, b) = (sample(), sample());
        let spaces = Spaces::new(LONG);
        let late = spaces.arrive();
        let (newer, rx) = open(&spaces, b.path(), false);
        assert!(spaces.open(late, a.path(), true, |_| {}).is_err());
        wait_done(&rx);
        assert!(spaces.get(newer.session).is_ok());
        assert_watched(b.path(), &rx);
    }

    #[test]
    fn switching_back_and_forth_ends_in_the_last_state() {
        let d = sample();
        let spaces = Spaces::new(LONG);
        let (first, rx) = open(&spaces, d.path(), false);
        wait_done(&rx);
        let space = spaces.get(first.session).unwrap();
        for _ in 0..50 {
            spaces.close();
            assert_eq!(open(&spaces, d.path(), false).0.session, first.session);
        }
        let (_, rx) = open(&spaces, d.path(), false);
        assert_watched(d.path(), &rx);
        for _ in 0..50 {
            open(&spaces, d.path(), false);
            spaces.close();
        }
        until("ngừng theo dõi", || suspended(&space));
        std::thread::sleep(Duration::from_millis(300));
        assert!(suspended(&space));
    }

    #[test]
    fn menu_and_open_refuse_names_windows_would_misread() {
        let d = tempfile::tempdir().unwrap();
        for name in ["note.txt", "note.txt."] {
            std::fs::write(format!(r"\\?\{}\{name}", d.path().display()), "x").unwrap();
        }
        let spaces = Spaces::new(LONG);
        let (opened, rx) = open(&spaces, d.path(), false);
        wait_done(&rx);
        let space = spaces.get(opened.session).unwrap();
        let id = |name: &str| space.find(&d.path().join(name)).unwrap();
        let (_, path) = spaces.target(opened.session, id("note.txt")).unwrap();
        assert_eq!(path, d.path().join("note.txt"));
        let err = spaces.target(opened.session, id("note.txt.")).map(|t| t.1).unwrap_err();
        assert_eq!(err.code, ErrorCode::Unsupported);
        let missing = spaces.target(opened.session, 999).map(|t| t.1).unwrap_err();
        assert_eq!(missing.code, ErrorCode::NotFound);
    }
}
