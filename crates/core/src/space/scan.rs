//! Quét một thư mục và mọi cấp bên dưới bằng vài luồng ưu tiên thấp.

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
    /// Tăng mỗi khi cây đổi.
    pub(crate) version: u64,
    pub(crate) phase: Phase,
    /// Đã phát `Stale`.
    pub(crate) stale: bool,
    pub(crate) finished_ms: Option<i64>,
    /// Lúc phát `Progress` gần nhất.
    progressed: Option<Instant>,
}

impl State {
    /// Phiên bản, số file, số byte.
    pub(crate) fn totals(&self) -> (u64, u64, u64) {
        let (bytes, files) = self.tree.totals();
        (self.version, u64::from(files), bytes)
    }

    /// Trạng thái hiện tại dưới dạng một sự kiện.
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

/// Các thư mục chờ đọc, vào trước ra trước.
struct Queue {
    dirs: VecDeque<u32>,
    /// Số luồng đang đọc; còn luồng đọc thì còn có thể có thư mục mới.
    busy: usize,
    closed: bool,
    /// Chưa bắt đầu theo dõi xong; luồng quét phải chờ, để không lọt thay đổi nào.
    held: bool,
}

#[derive(Default)]
struct Threads {
    scan: Vec<JoinHandle<()>>,
    watch: Option<JoinHandle<()>>,
}

type Listener = Box<dyn Fn(SpaceEvent) + Send + Sync>;

/// Một mục vừa đọc, chưa vào cây.
pub(super) struct Found {
    pub(super) name: Vec<u16>,
    pub(super) dir: bool,
    /// Các cờ `tree::ATTRIBUTES`.
    pub(super) attributes: u8,
    /// Độ dài file, kể cả khi file chỉ có trên đám mây.
    pub(super) size: u64,
    pub(super) modified_ms: i64,
}

impl Found {
    /// Junction và liên kết mềm mang cờ `LINK`: không đi theo. Reparse point khác, như thư mục
    /// OneDrive, vẫn là thư mục thường.
    fn read(entry: &DirEntry) -> Option<Self> {
        // Trên Windows, metadata lấy từ kết quả liệt kê nên không tốn thêm lời gọi.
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

    /// Thư mục cần đọc tiếp bên trong.
    pub(super) fn enters(&self) -> bool {
        self.dir && self.attributes & LINK == 0
    }
}

/// Các mục trong một thư mục, kèm lỗi nếu đọc không được hoặc đọc dở. `None` nếu `cancelled`
/// bật giữa chừng.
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

/// Cây dung lượng của một thư mục, tự cập nhật khi file thay đổi.
///
/// Người nghe được gọi từ luồng nền, lần lượt từng sự kiện; trong đó không được gọi `stop`,
/// `subscribe`, `suspend` hay `resume`.
pub struct Space {
    /// Đường dẫn gốc, không có `\\?\`.
    pub(super) root: PathBuf,
    /// Số hiệu của gốc lúc bắt đầu quét, giữ nguyên qua mọi lần `resume`: cây chỉ đúng với thư mục
    /// ấy, không đúng với thư mục khác được đặt vào cùng đường dẫn. `None` nếu ổ không cho biết.
    pub(super) home: OnceLock<Option<[u32; 3]>>,
    state: Mutex<State>,
    /// Chỉ mục tên cho tìm kiếm; trống cho tới lần tìm đầu tiên. Khóa này được lấy trước `state`.
    pub(crate) index: Mutex<Index>,
    /// Khóa này được lấy trước `state`, để sự kiện đến đúng thứ tự.
    listener: Mutex<Listener>,
    queue: Mutex<Queue>,
    ready: Condvar,
    cancelled: AtomicBool,
    /// Để `resume` giao bản sao cho luồng theo dõi.
    me: Weak<Space>,
    /// Khóa này được lấy trước mọi khóa khác; luồng quét và luồng theo dõi không lấy nó.
    threads: Mutex<Threads>,
    /// Bảo luồng theo dõi thoát.
    pub(super) halt: AtomicBool,
    /// Đánh thức luồng theo dõi: lần quét kết thúc, phải thoát, hoặc có mục trong `requests`.
    pub(super) signal: Event,
    /// Các nút cần đọc lại theo yêu cầu của `refresh`.
    pub(super) requests: Mutex<Vec<u32>>,
}

/// Đường dẫn như người dùng thấy: dấu "\", không có `\\?\`.
fn tidy(path: &Path) -> PathBuf {
    let path = normalize(path);
    let short = plain(&path);
    // `\\?\Volume{…}` bỏ tiền tố đi thì không còn là đường dẫn.
    if short.is_absolute() { short } else { path }
}

fn same_part(a: Component, b: Component) -> bool {
    let wide = |c: Component| c.as_os_str().encode_wide().collect::<Vec<u16>>();
    same_name_ignoring_case(&wide(a), &wide(b))
}

impl Space {
    /// Mở, theo dõi và quét `root` ở luồng nền. Bỏ `Arc` không dừng các luồng ấy, vì chúng giữ
    /// bản sao riêng: phải gọi `suspend`.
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

    /// Cây chưa quét: hàng đợi mới có thư mục gốc.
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

    /// Gọi `make` khi đang giữ khóa người nghe, nên việc đổi trạng thái và phát sự kiện
    /// của nó không bị luồng khác chen vào giữa.
    pub(crate) fn emit(&self, make: impl FnOnce(&mut State) -> Option<SpaceEvent>) {
        let listener = lock(&self.listener);
        let event = make(&mut self.lock());
        if let Some(event) = event {
            listener(event);
        }
    }

    /// Kết thúc lần quét và phát trạng thái mới; không làm gì nếu nó đã kết thúc.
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

    /// Thay người nghe cũ, và báo ngay cho người nghe mới trạng thái hiện tại, gồm cả `Stale`
    /// nếu cây đã cũ.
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

    /// Nút ứng với đường dẫn này, nếu nằm trong phần đã quét.
    pub fn find(&self, path: &Path) -> Option<u32> {
        let path = tidy(path);
        let mut parts = path.components();
        for own in self.root.components() {
            if !same_part(own, parts.next()?) {
                return None;
            }
        }
        let state = self.lock();
        // Gốc đọc không được thì không có gì để dùng lại.
        if matches!(state.phase, Phase::Failed(_)) {
            return None;
        }
        parts.try_fold(ROOT, |at, part| match part {
            Component::Normal(name) => state.tree.child(at, &name.encode_wide().collect::<Vec<u16>>()),
            _ => None,
        })
    }

    /// Như `find`, nhưng chỉ khi cây còn dùng được để mở `path`:
    ///
    /// - Gốc vẫn là thư mục đã quét.
    /// - Cây đã dừng thì chỉ dùng lại cho chính gốc. Quét theo từng cấp, nên thư mục con thường
    ///   chưa đọc hoặc mới đọc được cấp đầu, và cây đã dừng cũng không còn được theo dõi.
    ///
    /// Hỏi ổ đĩa, nên có thể đứng chờ.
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

    /// Thư mục gốc của cây.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Cỡ các thư mục để đem so lần sau; chỉ khi đã quét hết, vì cỡ dở dang làm so sai.
    pub fn folder_sizes(&self, least: u64) -> Option<std::collections::BTreeMap<String, u64>> {
        let state = self.lock();
        matches!(state.phase, Phase::Done).then(|| state.tree.folder_sizes(least))
    }

    /// Đã quét hết, không bị dừng hay lỗi.
    pub fn is_complete(&self) -> bool {
        matches!(self.lock().phase, Phase::Done)
    }

    /// Lúc quét xong (mili giây Unix).
    pub fn finished_ms(&self) -> Option<i64> {
        self.lock().finished_ms
    }

    /// Dừng quét, giữ phần đã có. Không làm gì nếu lần quét đã kết thúc. Luồng theo dõi vẫn còn
    /// để phục vụ `refresh`, cho tới khi gọi `suspend`.
    pub fn stop(&self) {
        self.close();
        self.end(|state| {
            state.phase = Phase::Stopped;
            state.tree.shrink();
        });
    }

    /// Dừng quét và ngừng theo dõi, chờ các luồng kết thúc. Khi hàm này trả về thì không còn
    /// sự kiện nào nữa. Đang quét dở thì coi như `stop`.
    pub fn suspend(&self) {
        let mut threads = lock(&self.threads);
        self.halt.store(true, Atomic::Relaxed);
        self.signal.set();
        self.stop();
        let watch = threads.watch.take();
        for thread in threads.scan.drain(..).chain(watch) {
            // Luồng hỏng thì cũng đã kết thúc.
            let _ = thread.join();
        }
    }

    /// Theo dõi lại cây đã quét xong, sau `suspend`. Thay đổi xảy ra sau khi hàm này trả về
    /// chắc chắn được thấy; thay đổi trong lúc ngừng thì không, trừ khi chính gốc đã mất hay bị
    /// thay: khi đó phát `Failed`. Không làm gì nếu cây chưa quét
    /// xong hoặc đang được theo dõi.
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

    /// Chạy luồng theo dõi. Người gọi giữ khóa `threads`, và luồng trước đó đã kết thúc.
    fn start_watching(&self, threads: &mut Threads) {
        let Some(space) = self.me.upgrade() else { return };
        self.halt.store(false, Atomic::Relaxed);
        lock(&self.queue).held = true;
        threads.watch = Some(std::thread::spawn(move || space.watch()));
    }

    /// Đã bắt đầu theo dõi, hoặc biết là không theo dõi được: cho luồng quét chạy.
    pub(super) fn release(&self) {
        lock(&self.queue).held = false;
        self.ready.notify_all();
    }

    fn wait<'a>(&self, queue: MutexGuard<'a, Queue>) -> MutexGuard<'a, Queue> {
        self.ready.wait(queue).unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Bỏ các thư mục còn chờ và cho mọi luồng quét thoát.
    ///
    /// `cancelled` phải được bật khi đang giữ khóa hàng đợi, sau khi đã đóng: luồng thấy nó
    /// sẽ bỏ dở thư mục đang đọc, và nếu khi đó hàng đợi còn mở thì luồng ấy tưởng đã hết
    /// việc, báo `Done` cho một cây dở dang.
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

    /// Thư mục kế tiếp; `None` khi hết việc.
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

    /// Đọc một thư mục vào cây, trả về các thư mục con. Không giữ khóa cây khi đọc ổ đĩa.
    fn read(&self, id: u32) -> Vec<u32> {
        let Some(dir) = self.path_of(id) else { return Vec::new() };
        if id == ROOT && !dir.is_absolute() {
            self.fail(SfeError::new(ErrorCode::Invalid, "Đường dẫn phải đầy đủ, ví dụ C:\\Users."));
            return Vec::new();
        }
        let Some((found, error)) = list(&dir, &self.cancelled) else { return Vec::new() };
        // Gốc lỗi thì cả lần quét lỗi; thư mục con lỗi thì đánh dấu rồi quét tiếp.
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
            // Đã dừng thì cây đứng yên.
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
        // Phát trước khi giao thư mục con, để `Progress` đầu tiên không bị `Done` vượt mặt.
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

    /// Cây không có luồng quét, để tự dựng tình huống.
    fn idle() -> Space {
        Space::new(Path::new(r"C:\x"), Box::new(|_| {}))
    }

    #[test]
    fn cancel_is_not_seen_before_the_queue_closes() {
        let space = Arc::new(idle());
        // Giữ hàng đợi để `stop` không đóng được nó.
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

    /// Cờ của mục này trong thư mục gốc, kể cả khi nó là liên kết.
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
        // Mở một chỗ đi qua liên kết thì phải đọc mới, vì cây không có gì bên trong nó.
        assert!(space.find(&link).is_none() && space.find(&link.join("inner")).is_none());

        // Đọc lại theo yêu cầu cũng không được đi vào liên kết.
        let link_id = {
            let state = space.lock();
            state.tree.all_children(ROOT).find(|&id| state.tree.node(id).unwrap().flags & LINK != 0).unwrap()
        };
        space.refresh(link_id);
        std::fs::write(d.path().join("new.txt"), "x").unwrap();
        wait_for(&rx, |e| matches!(e, SpaceEvent::Changed { files: 3, bytes: 12, .. }));
        assert_eq!(space.lock().tree.all_children(link_id).count(), 0);
        assert_eq!(flags(&space, "link"), Some(DIR | LINK));

        // Đổi thuộc tính ẩn cũng là một thay đổi.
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
        // Không chạy luồng quét, nên lần quét chắc chắn còn dở.
        let space = Space::new(Path::new(r"C:\x"), Box::new(|_| {}));
        let (tx, rx) = mpsc::channel();
        space.subscribe(move |e| {
            let _ = tx.send(e);
        });
        let event = rx.try_recv().unwrap();
        assert!(matches!(event, SpaceEvent::Progress { version: 0, files: 0, bytes: 0 }), "{event:?}");
    }

    /// Cây được theo dõi nhưng không có luồng quét: test tự gọi `finish`.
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

        // Người nghe mới cũng được biết là đã cũ.
        let (tx, rx) = mpsc::channel();
        space.subscribe(move |e| {
            let _ = tx.send(e);
        });
        assert!(matches!(rx.try_recv().unwrap(), SpaceEvent::Done { .. }));
        assert!(matches!(rx.try_recv().unwrap(), SpaceEvent::Stale));

        // Không còn nghe, nhưng vẫn đọc lại khi được yêu cầu.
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
        // `ReadDirectoryChangesW` từ chối một file, giống như ổ không hỗ trợ theo dõi.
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

        // Người dùng đã bấm Dừng: không quét tiếp thư mục chưa đọc.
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
        // Không có luồng theo dõi: test tự gọi phần việc của nó.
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
