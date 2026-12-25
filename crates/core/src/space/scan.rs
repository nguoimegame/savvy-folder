//! Quét một thư mục và mọi cấp bên dưới bằng vài luồng ưu tiên thấp.

use std::collections::VecDeque;
use std::fs::DirEntry;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as Atomic};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use super::tree::{DIR, ROOT, SpaceRow, Tree, UNREADABLE};
use crate::error::{ErrorCode, SfeError};
use crate::listing::{is_cloud_only, normalize};
use crate::path::{exact, plain};
use crate::win::{ATTR_DIRECTORY, lower_thread_priority, same_name_ignoring_case, unix_ms};

const PROGRESS_EVERY: Duration = Duration::from_millis(250);
const MAX_THREADS: usize = 8;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SpaceEvent {
    Progress { version: u64, files: u64, bytes: u64 },
    Done { version: u64, files: u64, bytes: u64, unreadable: u32 },
    Stopped { version: u64, files: u64, bytes: u64 },
    Changed { version: u64, files: u64, bytes: u64, ids: Vec<u32> },
    Stale,
    Failed { error: SfeError },
}

enum Phase {
    Scanning,
    Done,
    Stopped,
    Failed(SfeError),
}

pub(super) struct State {
    pub(super) tree: Tree,
    /// Tăng mỗi khi cây đổi.
    pub(super) version: u64,
    unreadable: u32,
    phase: Phase,
    finished_ms: Option<i64>,
    /// Lúc phát `Progress` gần nhất.
    progressed: Option<Instant>,
}

impl State {
    fn totals(&self) -> (u64, u64, u64) {
        let root = self.tree.node(ROOT).expect("cây luôn có gốc");
        (self.version, u64::from(root.files), root.size)
    }

    /// Trạng thái hiện tại dưới dạng một sự kiện.
    fn event(&self) -> SpaceEvent {
        let (version, files, bytes) = self.totals();
        match &self.phase {
            Phase::Scanning => SpaceEvent::Progress { version, files, bytes },
            Phase::Done => SpaceEvent::Done { version, files, bytes, unreadable: self.unreadable },
            Phase::Stopped => SpaceEvent::Stopped { version, files, bytes },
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
}

type Listener = Box<dyn Fn(SpaceEvent) + Send + Sync>;

/// Một mục vừa đọc, chưa vào cây.
struct Found {
    name: Vec<u16>,
    dir: bool,
    size: u64,
    modified_ms: i64,
}

impl Found {
    /// `None` với junction và liên kết mềm: không đi theo. Reparse point khác, như thư mục
    /// OneDrive, vẫn là thư mục thường.
    fn read(entry: &DirEntry) -> Option<Self> {
        // Trên Windows, metadata lấy từ kết quả liệt kê nên không tốn thêm lời gọi.
        let meta = entry.metadata().ok()?;
        if meta.file_type().is_symlink() {
            return None;
        }
        let attributes = meta.file_attributes();
        Some(Self {
            name: entry.file_name().encode_wide().collect(),
            dir: attributes & ATTR_DIRECTORY != 0,
            // File chỉ có trên đám mây không chiếm chỗ trên ổ.
            size: if is_cloud_only(attributes) { 0 } else { meta.file_size() },
            modified_ms: unix_ms(meta.last_write_time()),
        })
    }
}

/// Cây dung lượng của một thư mục.
///
/// Người nghe được gọi từ luồng quét, lần lượt từng sự kiện; trong đó không được gọi
/// `stop` hay `subscribe`.
pub struct Space {
    /// Đường dẫn gốc, không có `\\?\`.
    pub(super) root: PathBuf,
    state: Mutex<State>,
    /// Khóa này được lấy trước `state`, để sự kiện đến đúng thứ tự.
    listener: Mutex<Listener>,
    queue: Mutex<Queue>,
    ready: Condvar,
    cancelled: AtomicBool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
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
    /// Mở và quét `root` ở luồng nền. Bỏ `Arc` không dừng lần quét, vì các luồng quét giữ
    /// bản sao riêng: phải gọi `stop`.
    pub fn open(root: &Path, on_event: impl Fn(SpaceEvent) + Send + Sync + 'static) -> Arc<Space> {
        let space = Arc::new(Space::new(root, Box::new(on_event)));
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
        for _ in 0..(threads / 2).clamp(1, MAX_THREADS) {
            let worker = space.clone();
            std::thread::spawn(move || worker.work());
        }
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
                unreadable: 0,
                phase: Phase::Scanning,
                finished_ms: None,
                progressed: None,
            }),
            listener: Mutex::new(on_event),
            queue: Mutex::new(Queue { dirs: VecDeque::from([ROOT]), busy: 0, closed: false }),
            ready: Condvar::new(),
            cancelled: AtomicBool::new(false),
            root,
        }
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// Gọi `make` khi đang giữ khóa người nghe, nên việc đổi trạng thái và phát sự kiện
    /// của nó không bị luồng khác chen vào giữa.
    fn emit(&self, make: impl FnOnce(&mut State) -> Option<SpaceEvent>) {
        let listener = lock(&self.listener);
        let event = make(&mut self.lock());
        if let Some(event) = event {
            listener(event);
        }
    }

    /// Thay người nghe cũ, và báo ngay cho người nghe mới trạng thái hiện tại.
    pub fn subscribe(&self, on_event: impl Fn(SpaceEvent) + Send + Sync + 'static) {
        let mut listener = lock(&self.listener);
        *listener = Box::new(on_event);
        let event = self.lock().event();
        listener(event);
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

    pub fn row(&self, id: u32) -> Option<SpaceRow> {
        self.lock().tree.row(id)
    }

    pub fn path_of(&self, id: u32) -> Option<PathBuf> {
        let path = self.lock().tree.path(&self.root, id)?;
        Some(exact(&path))
    }

    /// Đã quét hết, không bị dừng hay lỗi.
    pub fn is_complete(&self) -> bool {
        matches!(self.lock().phase, Phase::Done)
    }

    /// Lúc quét xong (mili giây Unix).
    pub fn finished_ms(&self) -> Option<i64> {
        self.lock().finished_ms
    }

    /// Dừng quét, giữ phần đã có. Không làm gì nếu lần quét đã kết thúc.
    pub fn stop(&self) {
        self.close();
        self.emit(|state| {
            if !matches!(state.phase, Phase::Scanning) {
                return None;
            }
            state.phase = Phase::Stopped;
            state.tree.shrink();
            Some(state.event())
        });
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
            if let Some(id) = queue.dirs.pop_front() {
                queue.busy += 1;
                return Some(id);
            }
            if queue.busy == 0 {
                return None;
            }
            queue = self.ready.wait(queue).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    fn finish(&self) {
        self.emit(|state| {
            if !matches!(state.phase, Phase::Scanning) {
                return None;
            }
            state.phase = Phase::Done;
            state.finished_ms = SystemTime::now().duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as i64);
            state.tree.shrink();
            Some(state.event())
        });
    }

    fn fail(&self, error: SfeError) {
        self.close();
        self.emit(|state| {
            if !matches!(state.phase, Phase::Scanning) {
                return None;
            }
            state.phase = Phase::Failed(error);
            Some(state.event())
        });
    }

    /// Đọc một thư mục vào cây, trả về các thư mục con. Không giữ khóa cây khi đọc ổ đĩa.
    fn read(&self, id: u32) -> Vec<u32> {
        let Some(dir) = self.path_of(id) else { return Vec::new() };
        if id == ROOT && !dir.is_absolute() {
            self.fail(SfeError::new(ErrorCode::Invalid, "Đường dẫn phải đầy đủ, ví dụ C:\\Users."));
            return Vec::new();
        }
        let mut found = Vec::new();
        let mut error = None;
        match std::fs::read_dir(&dir) {
            Ok(entries) => {
                for entry in entries {
                    if self.cancelled.load(Atomic::Relaxed) {
                        return Vec::new();
                    }
                    match entry {
                        Ok(entry) => found.extend(Found::read(&entry)),
                        Err(e) => {
                            error = Some(e);
                            break;
                        }
                    }
                }
            }
            Err(e) => error = Some(e),
        }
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
                let flags = if item.dir { DIR } else { 0 };
                let size = if item.dir { 0 } else { item.size };
                let child = state.tree.add(id, &item.name, flags, size, item.modified_ms);
                if item.dir {
                    subdirs.push(child);
                }
            }
            if error.is_some() {
                state.tree.mark(id, UNREADABLE);
                state.unreadable += 1;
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
}
