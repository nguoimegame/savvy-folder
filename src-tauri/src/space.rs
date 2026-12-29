//! Lệnh của Bản đồ dung lượng. `Spaces` giữ tối đa một cây.
//!
//! Mỗi lệnh mở, đóng được cấp số thứ tự ngay khi tới, nên lệnh chậm chân không lật ngược được
//! lệnh bấm sau. `subscribe`, `resume`, `suspend` có thể đứng chờ (ổ mạng đã mất) nên chạy ở luồng
//! riêng, qua `Kept::settle`.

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
use sfe_core::space::{Space, SpaceEvent, SpaceRow, TileMap, TileRequest};
use sfe_shell::{LoadedMenu, MenuOutcome, ShellHost};
use sfe_core::sync::lock;
use tauri::ipc::{Channel, CommandArg, CommandItem, Invoke, InvokeError};
use tauri::{Manager, State, Wry};

use crate::sessions::{Sessions, not_found, refuse_ambiguous};
use crate::support::{blocking, on_shell};

/// Cây đã quét xong được giữ chừng này sau khi về Danh sách.
pub const KEEP: Duration = Duration::from_secs(5 * 60);

type Listener = Box<dyn Fn(SpaceEvent) + Send + Sync>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub(crate) session: u32,
    /// Nút ứng với thư mục được mở.
    pub(crate) focus: u32,
    /// Lúc quét xong (mili giây Unix); `None` khi chưa xong.
    scanned_ms: Option<i64>,
    /// Đã từng ngừng theo dõi sau lần quét, nên có thể sót thay đổi.
    pub(crate) gap: bool,
}

/// Một cây cùng việc nó phải làm.
struct Kept {
    space: Arc<Space>,
    /// Đang ở Bản đồ: theo dõi. Không thì `suspend`.
    watching: AtomicBool,
    /// Người nghe mới, chưa giao cho cây.
    listener: Mutex<Option<Listener>>,
    gate: Mutex<()>,
}

impl Kept {
    /// Đưa cây về đúng trạng thái đang muốn. Các lần gọi chạy lần lượt và đều đọc ý muốn mới nhất,
    /// nên luồng nào chạy trước cũng được.
    fn settle(&self) {
        let _gate = lock(&self.gate);
        let listener = lock(&self.listener).take();
        if let Some(listener) = listener {
            self.space.subscribe(listener);
        }
        if self.watching.load(SeqCst) {
            self.space.resume();
        } else {
            // Phải gọi trước khi bỏ cây: bỏ `Arc` không dừng các luồng của nó.
            self.space.suspend();
        }
    }
}

struct Held {
    tree: Arc<Kept>,
    session: u32,
    /// Số của lệnh đóng; `None` khi đang ở Bản đồ.
    closed: Option<u32>,
    gap: bool,
}

pub struct Spaces {
    keep: Duration,
    /// Số của lệnh mở, đóng mới nhất.
    latest: AtomicU32,
    /// Số của lệnh mở có người nghe còn được nhận sự kiện; 0 là không ai.
    live: Arc<AtomicU32>,
    /// Không gọi hàm nào của `Space` có thể chờ khi đang giữ khóa này: `space_close` lấy nó ở
    /// luồng chính.
    current: Mutex<Option<Held>>,
}

pub(crate) fn closed_error() -> SfeError {
    SfeError::new(ErrorCode::NotFound, "Bản đồ này đã đóng.")
}

impl Spaces {
    pub fn new(keep: Duration) -> Arc<Self> {
        Arc::new(Self { keep, latest: AtomicU32::new(0), live: Arc::default(), current: Mutex::default() })
    }

    /// Cấp số cho một lệnh. Phải gọi ngay khi lệnh tới, theo đúng thứ tự người dùng bấm.
    pub fn arrive(&self) -> u32 {
        self.latest.fetch_add(1, SeqCst) + 1
    }

    /// Mở bản đồ cho `path`: dùng lại cây đang giữ nếu được, không thì quét mới. `order` lấy từ
    /// `arrive`; đã có lệnh mới hơn thì không làm gì và trả lỗi. Có thể đứng chờ khóa cây
    /// và ổ đĩa.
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
        // `is_complete`, `reusable` chờ khóa cây (có thể đang chia ô) và ổ đĩa nên không giữ `current`.
        let reusable = held.and_then(|(tree, closed)| {
            // Cây quét dở đã đóng thì sắp bị bỏ.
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

    /// Về Danh sách: ngừng quét và theo dõi. Cây quét dở bị bỏ ngay, cây đã xong được giữ `keep`.
    /// Không đứng chờ.
    pub fn close(self: &Arc<Self>) {
        self.close_at(self.arrive());
    }

    /// Như `close`, nhưng chỉ khi chưa có lệnh nào tới sau lệnh mở mang số `opened`: có rồi thì cây
    /// là của lệnh đó. Gọi ở luồng cấp số.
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
            // Không giữ cây trong lúc chờ, để nó được trả ngay nếu bị cây khác thay.
            drop(tree);
            if complete {
                std::thread::sleep(spaces.keep);
            }
            let mut current = lock(&spaces.current);
            // Mở lại rồi thì thôi.
            if current.as_ref().is_some_and(|h| h.closed == Some(order)) {
                *current = None;
            }
        });
    }

    /// Cây và đường dẫn thật của một ô, để đưa cho Windows.
    pub(crate) fn target(&self, session: u32, id: u32) -> Result<(Arc<Space>, PathBuf), SfeError> {
        let space = self.get(session)?;
        let path = space.path_of(id).ok_or_else(not_found)?;
        refuse_ambiguous(std::slice::from_ref(&path))?;
        Ok((space, path))
    }
}

/// `space_open(path, force, onEvent)`. Không đi qua `generate_handler!`: lệnh bất đồng bộ của
/// Tauri đọc tham số và chạy ở luồng khác, không còn theo thứ tự người dùng bấm. Hàm này được gọi
/// ở luồng chính, nên số thứ tự được cấp đúng thứ tự.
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

/// Thư mục nào lớn lên từ lần quét trước, và nhớ lần này. `None`: chưa quét xong hay chưa có gì để so.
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
    // Cây có thể rộng hơn thư mục đang xem, nên trả đường dẫn đầy đủ.
    Ok(found.map(|mut growth| {
        for item in &mut growth.items {
            let full = if item.path.is_empty() { root.clone() } else { root.join(&item.path) };
            item.path = sessions.remember(exact(&full));
        }
        growth
    }))
}

/// Menu chuột phải của Windows. Người dùng đã chọn một lệnh thì đọc lại ô này.
///
/// Không bao giờ gọi cho ô `rest` hay `free`: `id` của chúng là thư mục chứa (hoặc gốc ổ), nên lệnh
/// Xóa trong menu sẽ xóa cả thư mục ấy. Ở đây chỉ có `id` nên không phân biệt được; giao diện phải
/// chặn (`isItem`).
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

/// Các lệnh của app khác cho menu mà app tự vẽ. Như `space_menu`, không gọi cho ô `rest` hay `free`.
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

/// Chạy một lệnh của menu đã nạp rồi đọc lại ô này.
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

/// Mở bằng app mặc định. Như `space_menu`, không bao giờ gọi cho ô `rest` hay `free`: `id` của
/// chúng là thư mục chứa.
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

/// Đồng bộ, để đến đúng thứ tự; không đứng chờ gì.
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

    const WAIT: Duration = Duration::from_secs(10);
    const LONG: Duration = Duration::from_secs(60);
    const SHORT: Duration = Duration::from_millis(100);
    /// Lâu hơn một đợt gom thay đổi (500 ms), để biết chắc là không có sự kiện.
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

    /// Bỏ các sự kiện đã tới, rồi đòi không còn gì tới nữa.
    fn assert_silent(rx: &Receiver<SpaceEvent>) {
        rx.try_iter().count();
        match rx.recv_timeout(QUIET) {
            Ok(event) => panic!("vẫn còn sự kiện: {event:?}"),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
        }
    }

    /// Ghi file mới cho tới khi người nghe được báo `Changed`.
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

    /// Cây đã ngừng theo dõi: chỉ còn `Spaces` và test giữ nó, không luồng nào.
    fn suspended(space: &Arc<Space>) -> bool {
        Arc::strong_count(space) == 2
    }

    /// Mọi luồng của cây đã kết thúc và không còn ai giữ nó.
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
        // Người nghe mới được báo trạng thái hiện tại, người cũ thôi nhận.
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
        // Đã từng đóng thì vẫn báo, kể cả khi vào thư mục con sau đó.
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

    /// Mở một cây mà luồng quét bị giữ lại ngay ở sự kiện đầu, cho tới khi thả `Sender`.
    /// `Receiver` nhận các sự kiện sau sự kiện đó.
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

    /// Gốc bị thay bằng một thư mục khác mang cùng tên, như khi đổi USB trên cùng một chữ cái ổ.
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

        // Mở thư mục con cũng phải thấy gốc đã bị thay.
        let (second, rx) = open(&spaces, &root.join("sub"), false);
        assert_ne!(second.session, first.session);
        assert_eq!((second.scanned_ms, second.gap), (None, false));
        wait_done(&rx);
        let space = spaces.get(second.session).unwrap();
        assert!(space.find(&root.join(r"sub\mới.bin")).is_some());
        assert!(space.find(&root.join(r"sub\cũ.bin")).is_none());
    }

    /// Dừng khi mới đọc xong gốc: các thư mục con có tên trong cây nhưng chưa được đọc.
    fn stop_after_the_root(spaces: &Arc<Spaces>, root: &Path) -> (Opened, Receiver<SpaceEvent>) {
        let (opened, release, rx) = open_stuck(spaces, root);
        let space = spaces.get(opened.session).unwrap();
        let stopping = std::thread::spawn(move || space.stop());
        // `stop` đóng hàng đợi rồi mới chờ người nghe.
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

        // Chính thư mục đã bấm Dừng thì giữ phần đã có.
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
        // Kể cả `Stopped` của lúc ngừng cũng không tới giao diện nữa.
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

    /// Cây quét dở đã được trả mà người nghe không nhận thêm gì.
    fn assert_nothing_more(rx: &Receiver<SpaceEvent>) {
        let event = rx.try_recv();
        assert!(matches!(event, Err(mpsc::TryRecvError::Disconnected)), "{event:?}");
    }

    /// Cây đã được trả thì người nghe của nó cũng không còn.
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

        // Cũng không được theo dõi lại cây đang giữ.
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
