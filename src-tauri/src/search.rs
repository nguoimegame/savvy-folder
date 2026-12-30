//! Search commands. Search sessions share `Sessions` with folder sessions, so the file table
//! reuses `rows`, `open_item`… directly; the tree is borrowed from `Spaces`.

use std::path::Path;
use std::sync::{Arc, OnceLock, Weak};

use serde::{Deserialize, Serialize};
use sfe_core::error::SfeError;
use sfe_core::search::{Search, SearchEvent, SearchView};
use tauri::ipc::{Channel, CommandArg, CommandItem, Invoke, InvokeError};
use tauri::{AppHandle, Manager, State, Wry};

use crate::sessions::Sessions;
use crate::support::blocking;
use crate::space::{Spaces, closed_error};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchOpened {
    session: u32,
    /// Read generation number. An item `id` is valid only within the same read generation.
    tree: u32,
    /// Watching paused at least once after reading finished, so changes may have been missed.
    gap: bool,
    /// Query syntax was invalid, so it is treated as empty.
    error: Option<SfeError>,
}

/// Opens a search session in `path`, replacing the previous one. `order` works as in
/// `Spaces::open`.
fn open(
    sessions: &Sessions,
    spaces: &Spaces,
    order: u32,
    path: &Path,
    force: bool,
    view: SearchView,
    on_event: impl Fn(SearchEvent) + Send + Sync + 'static,
) -> Result<SearchOpened, SfeError> {
    let error = view.check().err();
    let search: Arc<OnceLock<Weak<Search>>> = Arc::default();
    let listener = search.clone();
    let opened = spaces.open(order, path, force, move |event| {
        if let Some(search) = listener.get().and_then(Weak::upgrade) {
            search.space_changed(&event);
        }
    })?;
    let found = Search::detached(spaces.get(opened.session)?, opened.focus, view, on_event);
    let _ = search.set(Arc::downgrade(&found));
    // Events arriving before `search` was set were already ignored.
    found.refresh();
    let session = sessions.add_found(found.clone(), order).ok_or_else(|| {
        found.close();
        closed_error()
    })?;
    Ok(SearchOpened { session, tree: opened.session, gap: opened.gap, error })
}

/// `search_open(path, force, view, onEvent)`. Dispatched manually because it needs a sequence
/// number on the main thread, like `space_open`.
pub fn search_open(invoke: Invoke<Wry>) -> bool {
    let Invoke { message, resolver, acl } = invoke;
    let app: AppHandle = message.webview_ref().app_handle().clone();
    let order = app.state::<Arc<Spaces>>().arrive();
    resolver.respond_async(async move {
        let arg = |key| CommandItem { plugin: None, name: "search_open", key, message: &message, acl: &acl };
        let path = String::from_command(arg("path"))?;
        let force = bool::from_command(arg("force"))?;
        let view = SearchView::deserialize(arg("view")).map_err(|e| InvokeError::from(e.to_string()))?;
        let on_event = Channel::<SearchEvent>::from_command(arg("onEvent"))?;
        let opened = blocking(move || {
            let sessions = app.state::<Sessions>();
            open(&sessions, &app.state::<Arc<Spaces>>(), order, &sessions.resolve(&path), force, view, move |event| {
                let _ = on_event.send(event);
            })
        });
        Ok::<_, InvokeError>(opened.await?)
    });
    true
}

/// Returns the new result revision. On invalid query, returns an error and keeps old results.
#[tauri::command]
pub async fn search_set_view(sessions: State<'_, Sessions>, session: u32, view: SearchView) -> Result<u64, SfeError> {
    let search = sessions.found(session)?;
    blocking(move || search.set_view(view)).await
}

/// Stops reading and keeps what has been collected so far.
#[tauri::command(async)]
pub fn search_stop(sessions: State<'_, Sessions>, session: u32) -> Result<(), SfeError> {
    sessions.found(session)?.space().stop();
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::mpsc::{self, Receiver};
    use std::time::{Duration, Instant};

    use sfe_core::error::ErrorCode;
    use sfe_core::listing::{ListEvent, View};
    use sfe_core::path::MIXED_FOLDERS;
    use sfe_core::search::Phase;
    use sfe_core::space::{Space, SpaceEvent};
    use tempfile::TempDir;

    use super::*;

    const WAIT: Duration = Duration::from_secs(10);
    const LONG: Duration = Duration::from_secs(60);
    const SHORT: Duration = Duration::from_millis(100);

    struct App {
        sessions: Sessions,
        spaces: Arc<Spaces>,
    }

    fn app(keep: Duration) -> App {
        App { sessions: Sessions::default(), spaces: Spaces::new(keep) }
    }

    fn view(query: &str) -> SearchView {
        SearchView { query: query.into(), ..SearchView::default() }
    }

    impl App {
        fn search(&self, path: &Path, force: bool) -> (SearchOpened, Receiver<SearchEvent>) {
            let (tx, rx) = mpsc::channel();
            let order = self.spaces.arrive();
            let send = move |e| {
                let _ = tx.send(e);
            };
            (open(&self.sessions, &self.spaces, order, path, force, view("ke"), send).unwrap(), rx)
        }

        /// Opens the space map; returns the session and its tree.
        fn map(&self, path: &Path) -> (Arc<Space>, Receiver<SpaceEvent>) {
            let (tx, rx) = mpsc::channel();
            let order = self.spaces.arrive();
            let opened = self
                .spaces
                .open(order, path, false, move |e| {
                    let _ = tx.send(e);
                })
                .unwrap();
            (self.spaces.get(opened.session).unwrap(), rx)
        }

        fn found(&self, opened: &SearchOpened) -> Arc<Search> {
            self.sessions.found(opened.session).unwrap()
        }

        fn close(&self, opened: &SearchOpened) {
            self.sessions.close(&self.spaces, opened.session);
        }
    }

    fn sample() -> TempDir {
        let d = tempfile::tempdir().unwrap();
        for dir in ["a", "b"] {
            std::fs::create_dir(d.path().join(dir)).unwrap();
            std::fs::write(d.path().join(dir).join("ke.txt"), "x").unwrap();
        }
        d
    }

    fn done(rx: &Receiver<SearchEvent>) -> u32 {
        loop {
            if let SearchEvent::Status { phase: Phase::Done, total, .. } = rx.recv_timeout(WAIT).expect("chưa đọc xong") {
                return total;
            }
        }
    }

    fn map_done(rx: &Receiver<SpaceEvent>) {
        while !matches!(rx.recv_timeout(WAIT).expect("chưa quét xong"), SpaceEvent::Done { .. }) {}
    }

    fn until(what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + WAIT;
        while !done() {
            assert!(Instant::now() < end, "chờ quá lâu: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Adds matching files until more results appear.
    fn assert_live(dir: &Path, rx: &Receiver<SearchEvent>) {
        rx.try_iter().count();
        let end = Instant::now() + WAIT;
        let mut first = None;
        for i in 0.. {
            assert!(Instant::now() < end, "kết quả không tự cập nhật");
            std::fs::write(dir.join(format!("ke mới {i}.txt")), "x").unwrap();
            let pause = Instant::now() + Duration::from_secs(1);
            while let Ok(event) = rx.recv_timeout(pause.saturating_duration_since(Instant::now())) {
                if let SearchEvent::Status { total, .. } = event {
                    if total > *first.get_or_insert(total) || i > 0 {
                        return;
                    }
                }
            }
        }
    }

    #[test]
    fn search_and_map_share_one_tree() {
        let d = sample();
        let app = app(LONG);
        let (tree, map_rx) = app.map(d.path());
        map_done(&map_rx);

        let (whole, rx) = app.search(d.path(), false);
        assert!(!whole.gap);
        assert!(Arc::ptr_eq(app.found(&whole).space(), &tree));
        assert_eq!(done(&rx), 2);
        assert_live(d.path(), &rx);

        let (sub, rx) = app.search(&d.path().join("a"), false);
        assert!(sub.tree == whole.tree && Arc::ptr_eq(app.found(&sub).space(), &tree));
        assert_eq!(done(&rx), 1);
        assert!(app.sessions.found(whole.session).is_err(), "phiên tìm kiếm cũ phải đóng");

        let (again, map_rx) = app.map(d.path());
        assert!(Arc::ptr_eq(&again, &tree));
        map_done(&map_rx);

        let (fresh, rx) = app.search(d.path(), true);
        assert!(fresh.tree != whole.tree && !Arc::ptr_eq(app.found(&fresh).space(), &tree));
        assert!(done(&rx) >= 2);
        assert_live(d.path(), &rx);
    }

    #[test]
    fn a_bad_query_is_reported_on_open() {
        let d = sample();
        let app = app(LONG);
        let order = app.spaces.arrive();
        let opened = open(&app.sessions, &app.spaces, order, d.path(), false, view("size:abc"), |_| {}).unwrap();
        assert_eq!(opened.error.unwrap().code, ErrorCode::Invalid);
        assert!(app.search(d.path(), false).0.error.is_none());
    }

    #[test]
    fn a_late_close_does_not_stop_the_new_screen() {
        let (d, other) = (sample(), sample());
        let app = app(LONG);
        let (first, _) = app.search(d.path(), false);
        let (second, rx) = app.search(d.path(), false);
        app.close(&first);
        done(&rx);
        assert_live(d.path(), &rx);

        // Space map opened before the close-search command arrived.
        let (_, map_rx) = app.map(d.path());
        app.close(&second);
        map_done(&map_rx);
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(d.path().join("mới"), "x").unwrap();
        while !matches!(map_rx.recv_timeout(WAIT).expect("cây ngừng theo dõi"), SpaceEvent::Changed { .. }) {}

        // An earlier open that executes after a newer open is a no-op.
        let late = app.spaces.arrive();
        let (newer, rx) = app.search(d.path(), false);
        assert!(open(&app.sessions, &app.spaces, late, other.path(), false, view("ke"), |_| {}).is_err());
        assert!(app.sessions.found(newer.session).is_ok());
        done(&rx);

        for _ in 0..20 {
            let (search, _) = app.search(d.path(), false);
            app.close(&search);
            app.map(d.path());
            app.spaces.close();
        }
        let (_, rx) = app.search(d.path(), false);
        done(&rx);
        assert_live(d.path(), &rx);
    }

    #[test]
    fn keeps_a_finished_tree_only() {
        let d = sample();
        let quick = app(LONG);
        let (first, rx) = quick.search(d.path(), false);
        done(&rx);
        quick.close(&first);
        let (second, rx) = quick.search(d.path(), false);
        assert!(second.tree == first.tree && second.gap);
        done(&rx);

        let app = app(SHORT);
        let (first, rx) = app.search(d.path(), false);
        done(&rx);
        let tree = Arc::downgrade(app.found(&first).space());
        app.close(&first);
        assert!(app.sessions.found(first.session).is_err());
        until("trả RAM", || tree.strong_count() == 0);
        assert_ne!(app.search(d.path(), false).0.tree, first.tree);
    }

    #[test]
    fn a_replaced_root_is_read_anew() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("r");
        for file in [r"r\ke cũ.txt", r"khác\ke 1.txt", r"khác\ke 2.txt"] {
            let file = d.path().join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "x").unwrap();
        }
        let app = app(LONG);
        let (first, rx) = app.search(&root, false);
        assert_eq!(done(&rx), 1);
        let tree = app.found(&first).space().clone();
        app.close(&first);
        // Only `Spaces` and the test still hold the tree: watching has stopped.
        until("ngừng theo dõi", || Arc::strong_count(&tree) == 2);
        std::fs::rename(&root, d.path().join("r cũ")).unwrap();
        std::fs::rename(d.path().join("khác"), &root).unwrap();

        let (second, rx) = app.search(&root, false);
        assert!(second.tree != first.tree && !second.gap);
        assert_eq!(done(&rx), 2);
    }

    #[test]
    fn a_subfolder_of_a_stopped_tree_is_read_anew() {
        let d = sample();
        let app = app(LONG);
        let (tx, held) = mpsc::channel::<()>();
        let held = Mutex::new(Some(held));
        let (started, first_event) = mpsc::channel();
        let order = app.spaces.arrive();
        // Hold the scan thread right after reading root before stopping: `a` has not been read yet.
        let map = app
            .spaces
            .open(order, d.path(), false, move |_| {
                if let Some(held) = held.lock().unwrap().take() {
                    let _ = started.send(());
                    let _ = held.recv();
                }
            })
            .unwrap();
        first_event.recv_timeout(WAIT).unwrap();
        let space = app.spaces.get(map.session).unwrap();
        let stopping = std::thread::spawn(move || space.stop());
        std::thread::sleep(Duration::from_millis(200));
        drop(tx);
        stopping.join().unwrap();

        let (sub, rx) = app.search(&d.path().join("a"), false);
        assert_ne!(sub.tree, map.session);
        assert_eq!(done(&rx), 1);
    }

    #[test]
    fn closing_while_reading_drops_the_tree() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..500 {
            std::fs::create_dir(d.path().join(i.to_string())).unwrap();
        }
        let app = app(LONG);
        let (first, _) = app.search(d.path(), false);
        let tree = Arc::downgrade(app.found(&first).space());
        app.close(&first);
        // On a very fast machine, the tree finished already and was retained.
        until("bỏ cây đọc dở", || tree.upgrade().is_none_or(|space| space.is_complete()));
    }

    fn list(app: &App, dir: &Path) -> u32 {
        let (tx, rx) = mpsc::channel();
        let session = app.sessions.open_folder(0, dir, View::default(), move |e| {
            let _ = tx.send(e);
        });
        while !matches!(rx.recv_timeout(WAIT).unwrap(), ListEvent::Done { .. }) {}
        session
    }

    #[test]
    fn opening_a_folder_keeps_the_search() {
        let d = sample();
        let app = app(LONG);
        let old = list(&app, d.path());
        let (search, rx) = app.search(d.path(), false);
        done(&rx);
        assert_eq!(app.sessions.get(old).unwrap().page(0, 9).total, 2);

        let new = list(&app, &d.path().join("a"));
        assert!(app.sessions.get(old).is_err());
        assert_ne!(new, search.session);
        let page = app.sessions.get(search.session).unwrap().page(0, 9);
        let mut folders: Vec<_> = page.rows.iter().filter_map(|r| r.folder.as_deref()).collect();
        folders.sort_unstable();
        assert_eq!((page.total, folders), (2, vec!["a", "b"]));
        // Commands of one session type reject sessions of the other.
        assert!(app.sessions.found(new).is_err() && app.sessions.folder(search.session).is_err());
        assert_live(d.path(), &rx);
    }

    #[test]
    fn menu_needs_one_folder() {
        let d = sample();
        std::fs::write(format!(r"\\?\{}\ke.txt.", d.path().join("b").display()), "x").unwrap();
        std::fs::write(d.path().join(r"b\ke 2.txt"), "x").unwrap();
        let app = app(LONG);
        let (search, rx) = app.search(d.path(), false);
        done(&rx);
        let id = |folder: &str, name: &str| {
            let rows = app.found(&search).page(0, 9).rows;
            rows.iter().find(|r| r.name == name && r.folder.as_deref() == Some(folder)).unwrap().id
        };
        let menu = |ids: &[u32]| app.sessions.menu_paths(search.session, ids);
        let (a, b, b2) = (id("a", "ke.txt"), id("b", "ke.txt"), id("b", "ke 2.txt"));

        let error = menu(&[a, b]).unwrap_err();
        assert_eq!((error.code, error.message.as_str()), (ErrorCode::Unsupported, MIXED_FOLDERS));
        assert_eq!(menu(&[b2, b]).unwrap(), [d.path().join(r"b\ke 2.txt"), d.path().join(r"b\ke.txt")]);
        assert_eq!(menu(&[id("b", "ke.txt.")]).unwrap_err().code, ErrorCode::Unsupported);

        // File was deleted and a new file took its name: the old `id` must not resolve to the new file.
        std::fs::remove_file(d.path().join(r"a\ke.txt")).unwrap();
        until("bỏ mục đã xóa", || app.found(&search).path_of(a).is_none());
        std::fs::write(d.path().join(r"a\ke.txt"), "y").unwrap();
        let error = menu(&[a]).unwrap_err();
        assert_eq!((error.code, error.message.as_str()), (ErrorCode::NotFound, "Không tìm thấy mục này."));
        assert!(app.sessions.get(search.session).unwrap().ids_of(&["ke.txt".into()]).is_empty());
    }
}
