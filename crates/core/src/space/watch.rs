//! Theo dõi thay đổi của cây đã quét: nghe Windows báo, gom lại, rồi đọc lại đúng những thư mục
//! bị đổi và so với cây.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ffi::{OsString, c_void};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::{NonNull, null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering as Atomic};
use std::time::{Duration, Instant};

use super::scan::{Found, Phase, Space, SpaceEvent, list, lock};
use super::tree::{ATTRIBUTES, DIR, LINK, ROOT, Tree, UNREADABLE};
use crate::error::{ErrorCode, SfeError};
use crate::path::exact;
use crate::win::{lower_thread_priority, unix_ms};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateEventW(security: *const c_void, manual_reset: i32, signaled: i32, name: *const u16) -> *mut c_void;
    fn SetEvent(event: *mut c_void) -> i32;
    fn WaitForMultipleObjects(count: u32, handles: *const *mut c_void, all: i32, ms: u32) -> u32;
    fn ReadDirectoryChangesW(
        dir: *mut c_void,
        buffer: *mut c_void,
        len: u32,
        subtree: i32,
        filter: u32,
        returned: *mut u32,
        overlapped: *mut Overlapped,
        routine: *const c_void,
    ) -> i32;
    fn GetOverlappedResult(file: *mut c_void, overlapped: *mut Overlapped, bytes: *mut u32, wait: i32) -> i32;
    fn CancelIoEx(file: *mut c_void, overlapped: *mut Overlapped) -> i32;
    fn GetFileInformationByHandle(file: *mut c_void, info: *mut [u32; 13]) -> i32;
    fn GetLongPathNameW(short: *const u16, long: *mut u16, len: u32) -> u32;
}

const FILE_LIST_DIRECTORY: u32 = 0x1;
/// Đọc, ghi, xóa: app khác vẫn đổi tên, chuyển hay xóa được thư mục gốc và mọi thứ bên trong.
/// Riêng các thư mục chứa gốc thì Windows không cho đổi tên chừng nào gốc còn được mở.
const SHARE_ALL: u32 = 0x7;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
/// Tên file, tên thư mục, thuộc tính (file đám mây tải về hay trả lại), cỡ, ngày sửa, quyền.
const NOTIFY: u32 = 0x1 | 0x2 | 0x4 | 0x8 | 0x10 | 0x100;
const STATUS_PENDING: usize = 0x103;
const FILE_ACTION_ADDED: u32 = 1;
const FILE_ACTION_RENAMED_NEW_NAME: u32 = 5;
const ERROR_NOTIFY_ENUM_DIR: i32 = 1022;
const INFINITE: u32 = u32::MAX;
const WAIT_TIMEOUT: u32 = 258;

/// Ổ mạng không nhận bộ đệm lớn hơn 64 KB.
const BUFFER: usize = 64 * 1024;
const GATHER: Duration = Duration::from_millis(500);
/// Quá chừng này thư mục trong một đợt thì đọc lại từng cái không còn đáng.
const MAX_FOLDERS: usize = 2_000;
/// Quá chừng này tên mới trong một đợt cũng vậy.
const MAX_FRESH: usize = 100_000;
/// Windows không báo khi chính thư mục gốc bị chuyển đi (kể cả vào Thùng rác), nên phải hỏi.
const CHECK_ROOT: Duration = Duration::from_secs(2);
/// Nút đã gỡ vẫn chiếm bộ nhớ. Quá chừng này thì ngừng cập nhật; F5 dựng cây mới và trả lại.
const MAX_REMOVED: usize = 1_000_000;

/// Sự kiện của Windows.
pub(super) struct Event(OwnedHandle);

impl Event {
    /// `manual`: giữ trạng thái bật tới khi được tắt; không thì tự tắt khi có luồng chờ được.
    pub(super) fn new(manual: bool) -> Self {
        let handle = unsafe { CreateEventW(null(), i32::from(manual), 0, null()) };
        // Chỉ hỏng khi máy cạn tài nguyên, lúc đó tạo luồng cũng hỏng.
        assert!(!handle.is_null(), "không tạo được sự kiện: {}", io::Error::last_os_error());
        Self(unsafe { OwnedHandle::from_raw_handle(handle) })
    }

    pub(super) fn set(&self) {
        unsafe {
            SetEvent(self.0.as_raw_handle());
        }
    }
}

#[derive(PartialEq, Eq)]
enum Woken {
    Signal,
    Changes,
    Timeout,
    Failed,
}

/// Chờ `signal`, kết quả của `watch`, hoặc hết `limit`.
fn wait(signal: &Event, watch: Option<&Watch>, limit: Option<Duration>) -> Woken {
    let handles = [signal.0.as_raw_handle(), watch.map_or(null_mut(), |w| w.done.0.as_raw_handle())];
    let count = 1 + u32::from(watch.is_some());
    // Làm tròn lên, để không thức dậy ngay trước hạn rồi phải chờ thêm lần nữa.
    let ms = limit.map_or(INFINITE, |d| d.as_millis() as u32 + 1);
    match unsafe { WaitForMultipleObjects(count, handles.as_ptr(), 0, ms) } {
        0 => Woken::Signal,
        1 => Woken::Changes,
        WAIT_TIMEOUT => Woken::Timeout,
        _ => Woken::Failed,
    }
}

/// `OVERLAPPED` của Windows.
#[repr(C)]
struct Overlapped {
    internal: usize,
    internal_high: usize,
    offset: u64,
    event: *mut c_void,
}

/// Phần Windows ghi vào khi một lần đọc còn dang dở.
#[repr(C)]
struct Shared {
    overlapped: Overlapped,
    /// `u32` để đủ căn lề theo yêu cầu của `ReadDirectoryChangesW`.
    buffer: [u32; BUFFER / 4],
}

/// Một thư mục đang được theo dõi, cả các cấp bên dưới.
///
/// Phải tạo và dùng trong cùng một luồng: Windows hủy lần đọc khi luồng gọi nó kết thúc.
struct Watch {
    dir: File,
    /// Bật khi lần đọc xong. Windows tự tắt khi bắt đầu lần đọc mới.
    done: Event,
    /// Con trỏ trần, vì Windows ghi vào đây lúc nào không biết khi `pending`.
    shared: NonNull<Shared>,
    pending: bool,
}

impl Watch {
    /// Mở và bắt đầu nghe ngay.
    ///
    /// `dir` được giữ mở suốt lúc theo dõi, nên khi bản đồ của một ổ USB đang hiện thì Windows có
    /// thể báo ổ đang bận lúc người dùng bấm "Safely remove hardware". Chấp nhận như vậy: không
    /// giữ thì không nghe được. Về Danh sách là `suspend` đóng nó ngay.
    fn open(dir: &Path) -> io::Result<Self> {
        // Gọi `CreateFileW`, có xử lý sẵn đường dẫn dài.
        let dir = OpenOptions::new()
            .access_mode(FILE_LIST_DIRECTORY)
            .share_mode(SHARE_ALL)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED)
            .open(dir)?;
        let overlapped = Overlapped { internal: 0, internal_high: 0, offset: 0, event: null_mut() };
        let shared = Box::new(Shared { overlapped, buffer: [0; BUFFER / 4] });
        let mut watch = Self { dir, done: Event::new(true), shared: NonNull::from(Box::leak(shared)), pending: false };
        watch.start()?;
        Ok(watch)
    }

    fn start(&mut self) -> io::Result<()> {
        debug_assert!(!self.pending);
        let shared = self.shared.as_ptr();
        // SAFETY: không có lần đọc nào dang dở nên chưa ai khác dùng `shared`. Nó chỉ được giải
        // phóng trong `drop`, sau khi lần đọc này kết thúc.
        let ok = unsafe {
            (*shared).overlapped =
                Overlapped { internal: 0, internal_high: 0, offset: 0, event: self.done.0.as_raw_handle() };
            ReadDirectoryChangesW(
                self.dir.as_raw_handle(),
                (&raw mut (*shared).buffer).cast(),
                BUFFER as u32,
                1,
                NOTIFY,
                null_mut(),
                &raw mut (*shared).overlapped,
                null(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        self.pending = true;
        Ok(())
    }

    /// Lấy kết quả khi `done` đã bật, đưa từng loại thay đổi và tên cho `each`, rồi nghe tiếp. `false` nếu có quá
    /// nhiều thay đổi nên Windows đã bỏ bớt.
    fn read(&mut self, each: impl FnMut(u32, &[u16])) -> io::Result<bool> {
        let mut bytes = 0;
        let ok = unsafe {
            GetOverlappedResult(self.dir.as_raw_handle(), &raw mut (*self.shared.as_ptr()).overlapped, &mut bytes, 0)
        };
        let error = (ok == 0).then(io::Error::last_os_error);
        if self.in_flight() {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        self.pending = false;
        match error {
            Some(e) if e.raw_os_error() == Some(ERROR_NOTIFY_ENUM_DIR) => return Ok(false),
            Some(e) => return Err(e),
            None if bytes == 0 => return Ok(false),
            None => {}
        }
        // SAFETY: lần đọc đã xong, Windows không ghi vào bộ đệm nữa cho tới `start`.
        let data = unsafe {
            let buffer = (&raw const (*self.shared.as_ptr()).buffer).cast::<u8>();
            std::slice::from_raw_parts(buffer, (bytes as usize).min(BUFFER))
        };
        names(data, each);
        self.start()?;
        Ok(true)
    }

    /// Windows còn giữ `shared`.
    fn in_flight(&self) -> bool {
        self.pending
            && unsafe { (&raw const (*self.shared.as_ptr()).overlapped.internal).read_volatile() } == STATUS_PENDING
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if self.pending {
            let (dir, mut bytes) = (self.dir.as_raw_handle(), 0);
            unsafe {
                let overlapped = &raw mut (*self.shared.as_ptr()).overlapped;
                // Lỗi nghĩa là lần đọc vừa tự xong; đằng nào cũng phải chờ kết quả.
                CancelIoEx(dir, overlapped);
                GetOverlappedResult(dir, overlapped, &mut bytes, 1);
            }
        }
        // Chờ không được thì thà mất 64 KB còn hơn để Windows ghi vào vùng nhớ đã trả.
        if !self.in_flight() {
            // SAFETY: `shared` đến từ `Box::leak`, và không còn ai dùng.
            drop(unsafe { Box::from_raw(self.shared.as_ptr()) });
        }
    }
}

/// Loại thay đổi và tên trong một dãy `FILE_NOTIFY_INFORMATION`. Tên là đường dẫn tính từ thư mục đang theo dõi.
fn names(data: &[u8], mut each: impl FnMut(u32, &[u16])) {
    let number = |at: usize| Some(u32::from_ne_bytes(data.get(at..at + 4)?.try_into().ok()?));
    let mut name = Vec::new();
    let mut at = 0;
    // Mỗi mục: khoảng cách tới mục sau, loại thay đổi, số byte của tên, rồi tên.
    while let (Some(next), Some(action), Some(len)) = (number(at), number(at + 4), number(at + 8)) {
        let (next, len) = (next as usize, len as usize);
        let Some(bytes) = data.get(at + 12..at + 12 + len) else { return };
        name.clear();
        name.extend(bytes.chunks_exact(2).map(|c| u16::from_ne_bytes([c[0], c[1]])));
        each(action, &name);
        if next == 0 {
            return;
        }
        at += next;
    }
}

/// Tên các mục vừa được thêm vào một thư mục. Thư mục con mang tên này có thể đã bị thay bằng
/// thư mục khác, mà Windows không báo gì về nội dung của nó, nên phải đọc lại từ đầu.
type Fresh = HashSet<Vec<u16>>;

/// Các thư mục có mục bị đổi, gom trong một đợt.
#[derive(Default)]
pub(super) struct Batch {
    /// Theo đường dẫn tính từ gốc; rỗng là chính gốc.
    folders: HashMap<Vec<u16>, Fresh>,
    fresh: usize,
    /// Lúc phải xử lý.
    due: Option<Instant>,
}

impl Batch {
    /// Ghi nhận mục này đã đổi, tức là phải đọc lại thư mục chứa nó.
    fn add(&mut self, action: u32, name: &[u16]) {
        self.due.get_or_insert_with(|| Instant::now() + GATHER);
        if self.too_many() {
            return;
        }
        let slash = name.iter().rposition(|&c| c == u16::from(b'\\'));
        let (folder, own) = slash.map_or((&name[..0], name), |at| (&name[..at], &name[at + 1..]));
        if !self.folders.contains_key(folder) {
            self.folders.insert(folder.to_vec(), Fresh::new());
        }
        if matches!(action, FILE_ACTION_ADDED | FILE_ACTION_RENAMED_NEW_NAME) {
            let fresh = self.folders.get_mut(folder).expect("vừa thêm");
            self.fresh += usize::from(fresh.insert(own.to_vec()));
        }
    }

    fn too_many(&self) -> bool {
        self.folders.len() > MAX_FOLDERS || self.fresh > MAX_FRESH
    }
}

/// Một mục mới, chưa vào cây.
struct Added {
    found: Found,
    /// Vị trí của thư mục chứa nó trong cùng danh sách; `None` là thư mục đang đọc lại.
    parent: Option<usize>,
    unreadable: bool,
}

/// Các mục mới của `dir` cùng mọi thứ bên dưới, mục chứa đứng trước. `None` nếu `halt` bật.
fn gather(dir: &Path, new: Vec<Found>, halt: &AtomicBool) -> Option<Vec<Added>> {
    let mut all: Vec<Added> = Vec::with_capacity(new.len());
    let mut dirs = VecDeque::new();
    let take = |all: &mut Vec<Added>, dirs: &mut VecDeque<(usize, PathBuf)>, dir: &Path, found: Found, parent| {
        if found.enters() {
            dirs.push_back((all.len(), exact(&dir.join(OsString::from_wide(&found.name)))));
        }
        all.push(Added { found, parent, unreadable: false });
    };
    for found in new {
        take(&mut all, &mut dirs, dir, found, None);
    }
    while let Some((at, dir)) = dirs.pop_front() {
        let (inside, error) = list(&dir, halt)?;
        all[at].unreadable = error.is_some();
        for found in inside {
            take(&mut all, &mut dirs, &dir, found, Some(at));
        }
    }
    Some(all)
}

/// Khác biệt giữa một thư mục trong cây và trên ổ đĩa.
#[derive(Default)]
struct Diff {
    removed: HashSet<u32>,
    new: Vec<Found>,
    /// (nút, cờ, cỡ, ngày sửa)
    updated: Vec<(u32, u8, u64, i64)>,
    /// Có file đổi hoặc cờ đổi, không chỉ ngày sửa của thư mục con.
    files: bool,
}

/// So theo tên trùng hệt, nên đổi hoa thường cũng là gỡ rồi thêm. `whole`: `found` đủ mọi mục;
/// nếu không, mục vắng mặt có thể vẫn còn. Thư mục con có tên trong `fresh` được coi là mới.
fn compare(tree: &Tree, id: u32, found: Vec<Found>, whole: bool, fresh: &Fresh) -> Diff {
    let mut diff = Diff::default();
    let mut old: HashMap<&[u16], u32> = tree.all_children(id).map(|c| (tree.name(c), c)).collect();
    for item in found {
        let same = old.remove(item.name.as_slice()).and_then(|child| Some((child, tree.node(child)?)));
        match same {
            Some((child, node))
                if (node.flags ^ item.flags()) & (DIR | LINK) == 0 && !(item.dir && fresh.contains(&item.name)) =>
            {
                let marked = node.flags & ATTRIBUTES != item.attributes;
                let resized = !item.dir && tree.full_size(child) != item.size;
                if marked || resized || node.modified_ms != item.modified_ms {
                    diff.files |= marked || !item.dir;
                    diff.updated.push((child, item.attributes, item.size, item.modified_ms));
                }
            }
            other => {
                diff.removed.extend(other.map(|(child, _)| child));
                diff.new.push(item);
            }
        }
    }
    if whole {
        diff.removed.extend(old.into_values());
    }
    diff
}

/// Kết quả đọc lại một thư mục.
enum Reread {
    Same,
    Changed,
    /// Thư mục không còn ở chỗ cũ.
    Gone(SfeError),
    Halted,
}

fn is_gone(error: &SfeError) -> bool {
    // `Invalid`: chỗ ấy giờ là một file.
    matches!(error.code, ErrorCode::NotFound | ErrorCode::DriveGone | ErrorCode::Invalid)
}

/// Số hiệu của file hoặc thư mục đang mở: ổ, rồi vị trí trên ổ. Đổi tên không làm nó đổi.
fn identity(file: &File) -> Option<[u32; 3]> {
    // `BY_HANDLE_FILE_INFORMATION`: 13 số 32 bit.
    let mut info = [0; 13];
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) };
    (ok != 0).then(|| [info[7], info[11], info[12]])
}

fn root_handle(root: &Path) -> io::Result<File> {
    OpenOptions::new().access_mode(0).share_mode(SHARE_ALL).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(root)
}

/// Lỗi nếu ở `root` không còn gì, hoặc là một thư mục khác với `home`.
fn missing(root: &Path, home: Option<[u32; 3]>) -> Option<SfeError> {
    match root_handle(root) {
        Ok(now) => {
            let other = home.zip(identity(&now)).is_some_and(|(old, new)| old != new);
            other.then(|| SfeError::from_io(&io::ErrorKind::NotFound.into()))
        }
        Err(e) => Some(SfeError::from_io(&e)).filter(is_gone),
    }
}

/// Dạng đầy đủ của một đường dẫn có tên ngắn kiểu `PROGRA~1`.
fn long_path(path: &Path) -> Option<Vec<u16>> {
    let short: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut long = vec![0u16; 32_768];
    let len = unsafe { GetLongPathNameW(short.as_ptr(), long.as_mut_ptr(), long.len() as u32) } as usize;
    (len > 0 && len < long.len()).then(|| {
        long.truncate(len);
        long
    })
}

impl Space {
    /// Đọc lại thư mục chứa `id`, và cả `id` nếu nó là thư mục còn tồn tại. Chạy ở luồng theo
    /// dõi, sau khi quét xong; có khác thì phát `Changed`. Gọi khi đang `suspend` thì chờ tới
    /// `resume`. Cây đã dừng dở dang chỉ bỏ mục không còn và sửa mục đã biết, không quét thêm.
    pub fn refresh(&self, id: u32) {
        if !matches!(self.lock().phase, Phase::Failed(_)) {
            lock(&self.requests).push(id);
            self.signal.set();
        }
    }

    /// Lỗi nếu gốc không còn ở chỗ cũ, hoặc chỗ ấy giờ là một thư mục hay một ổ khác với lúc bắt
    /// đầu quét. Hỏi ổ đĩa, nên có thể đứng chờ.
    pub(super) fn missing_root(&self) -> Option<SfeError> {
        missing(&exact(&self.root), self.home.get().copied().flatten())
    }

    /// Luồng theo dõi: nghe từ trước khi quét, cập nhật cây sau khi quét xong.
    pub(super) fn watch(&self) {
        lower_thread_priority();
        let root = exact(&self.root);
        // Đường dẫn tương đối sẽ bị lần quét từ chối.
        let mut watch = if root.is_absolute() { Watch::open(&root).ok() } else { None };
        // Theo dõi lại thì hỏi ngay: gốc có thể đã bị thay trong lúc ngừng.
        let mut check = Instant::now() + if self.home.get().is_some() { Duration::ZERO } else { CHECK_ROOT };
        self.home.get_or_init(|| match &watch {
            Some(watch) => identity(&watch.dir),
            None => root_handle(&root).ok().and_then(|dir| identity(&dir)),
        });
        self.release();
        // Không nghe được, hoặc đã sót thay đổi.
        let mut lost = watch.is_none();
        let mut batch = Batch::default();
        while !self.halt.load(Atomic::Relaxed) {
            let (done, stopped) = match self.lock().phase {
                Phase::Scanning => (false, false),
                Phase::Done => (true, false),
                Phase::Stopped => (false, true),
                Phase::Failed(_) => return,
            };
            if lost || stopped {
                // Đóng ngay: thư mục gốc bị xóa có khi chỉ biến mất khi không còn ai mở nó.
                // Từ đây cây chỉ đổi theo `refresh`, cho tới khi người dùng quét lại.
                watch = None;
                batch = Batch::default();
            }
            if done {
                if lost || check <= Instant::now() {
                    if let Some(error) = self.missing_root() {
                        return self.lose_root(error);
                    }
                    check = Instant::now() + CHECK_ROOT;
                }
                if lost {
                    lost = false;
                    self.emit(|state| (!std::mem::replace(&mut state.stale, true)).then_some(SpaceEvent::Stale));
                }
            }
            if done || stopped {
                let due = batch.due.is_some_and(|due| due <= Instant::now());
                if !self.catch_up(if due { std::mem::take(&mut batch) } else { Batch::default() }) {
                    return;
                }
                if watch.is_some() && self.lock().tree.removed() > MAX_REMOVED {
                    lost = true;
                    continue;
                }
            }
            let until = done.then(|| batch.due.map_or(check, |due| due.min(check)));
            let limit = until.map(|at| at.saturating_duration_since(Instant::now()));
            match wait(&self.signal, watch.as_ref(), limit) {
                Woken::Signal | Woken::Timeout => {}
                Woken::Changes => {
                    let read = watch.as_mut().map(|w| w.read(|action, name| batch.add(action, name)));
                    lost = !matches!(read, Some(Ok(true))) || batch.too_many();
                }
                Woken::Failed => return,
            }
        }
    }

    /// Đọc lại các thư mục trong `batch` và những gì `refresh` yêu cầu. `false` nếu luồng theo
    /// dõi phải thoát; khi đó các yêu cầu được giữ lại cho lần `resume` sau.
    pub(super) fn catch_up(&self, batch: Batch) -> bool {
        let requests = std::mem::take(&mut *lock(&self.requests));
        let mut todo = self.requested(&requests);
        for (folder, fresh) in batch.folders {
            todo.entry(self.resolve(&folder)).or_default().extend(fresh);
        }
        let finished = todo.is_empty() || self.update(todo);
        if !finished {
            lock(&self.requests).extend(requests);
        }
        finished
    }

    /// Các thư mục phải đọc lại để làm mới những nút này.
    fn requested(&self, requests: &[u32]) -> BTreeMap<u32, Fresh> {
        let state = self.lock();
        let mut folders = BTreeMap::new();
        for &id in requests {
            let Some(at) = state.tree.living(id) else { continue };
            let Some(node) = state.tree.node(at) else { continue };
            if node.flags & (DIR | LINK) == DIR {
                folders.insert(at, Fresh::new());
            }
            if at == id && at != ROOT {
                folders.insert(node.parent, Fresh::new());
            }
        }
        folders
    }

    /// Thư mục trong cây ứng với đường dẫn tính từ gốc này, hoặc cấp gần nhất đã có: đọc lại nó
    /// sẽ thấy phần còn thiếu.
    fn resolve(&self, folder: &[u16]) -> u32 {
        let (at, whole) = self.descend(folder);
        // App cũ mở file bằng tên ngắn thì Windows báo lại đúng tên ngắn ấy.
        if whole || !folder.contains(&u16::from(b'~')) {
            return at;
        }
        let Some(long) = long_path(&self.root.join(OsString::from_wide(folder))) else { return at };
        // Gốc cũng có thể được mở bằng tên ngắn, nên chỉ lấy phần dưới gốc: số cấp không đổi.
        let is_sep = |c: &u16| *c == u16::from(b'\\');
        let depth = folder.split(is_sep).filter(|name| !name.is_empty()).count();
        let names: Vec<&[u16]> = long.split(is_sep).filter(|name| !name.is_empty()).collect();
        let below = &names[names.len().saturating_sub(depth)..];
        self.descend(&below.join(&u16::from(b'\\'))).0
    }

    /// Đi theo `folder` từ gốc, chừng nào còn gặp thư mục; `true` nếu đi được hết.
    fn descend(&self, folder: &[u16]) -> (u32, bool) {
        let state = self.lock();
        let is_dir = |&id: &u32| state.tree.node(id).is_some_and(|n| n.flags & DIR != 0);
        let mut at = ROOT;
        for name in folder.split(|&c| c == u16::from(b'\\')).filter(|name| !name.is_empty()) {
            match state.tree.child(at, name).filter(is_dir) {
                Some(child) => at = child,
                None => return (at, false),
            }
        }
        (at, true)
    }

    /// Đọc lại các thư mục này rồi phát một `Changed`, kể cả khi phải bỏ dở, vì phần đã sửa sẽ
    /// không hiện ra như khác biệt ở lần sau. `false` nếu luồng theo dõi phải thoát.
    fn update(&self, mut todo: BTreeMap<u32, Fresh>) -> bool {
        let mut finished = true;
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        // Cha có `id` nhỏ hơn con, nên được đọc trước: con đã bị xóa thì khỏi đọc.
        while let Some((id, fresh)) = todo.pop_first() {
            seen.insert(id);
            match self.reread(id, &fresh) {
                Reread::Same => {}
                Reread::Changed => ids.push(id),
                Reread::Gone(error) if id == ROOT => {
                    self.lose_root(error);
                    return false;
                }
                Reread::Gone(_) => {
                    let parent = self.lock().tree.node(id).map(|n| n.parent);
                    if let Some(parent) = parent.filter(|p| !seen.contains(p)) {
                        todo.entry(parent).or_default();
                    }
                }
                Reread::Halted => {
                    finished = false;
                    break;
                }
            }
            // Quyền có thể vừa được mở, mà việc đó chỉ báo về thư mục chứa nó.
            let state = self.lock();
            let closed = |c: &u32| state.tree.node(*c).is_some_and(|n| n.flags & UNREADABLE != 0);
            for child in state.tree.children(id).filter(closed).filter(|c| !seen.contains(c)) {
                todo.entry(child).or_default();
            }
        }
        self.emit(|state| {
            ids.retain(|&id| state.tree.node(id).is_some());
            let (version, files, bytes) = state.totals();
            let unreadable = state.tree.unreadable();
            (!ids.is_empty()).then_some(SpaceEvent::Changed { version, files, bytes, unreadable, ids })
        });
        finished
    }

    /// Đọc lại một thư mục và sửa cây theo. Không giữ khóa cây khi đọc ổ đĩa; giữa hai lần
    /// khóa cây không đổi, vì sau khi quét xong chỉ luồng theo dõi sửa nó.
    fn reread(&self, id: u32, fresh: &Fresh) -> Reread {
        let Some(dir) = self.path_of(id) else { return Reread::Same };
        let Some((found, error)) = list(&dir, &self.halt) else { return Reread::Halted };
        let unreadable = error.is_some();
        if let Some(error) = error.map(|e| SfeError::from_io(&e)).filter(is_gone) {
            return Reread::Gone(error);
        }
        // Ngày sửa của thư mục con được đọc cùng thư mục cha; gốc thì không có cha.
        let modified = (id == ROOT).then(|| std::fs::metadata(&dir).ok()).flatten();
        let diff = {
            let state = self.lock();
            let mut diff = compare(&state.tree, id, found, !unreadable, fresh);
            // Người dùng đã bấm Dừng: mục mới có thể kéo theo cả một lần quét dài.
            if matches!(state.phase, Phase::Stopped) {
                diff.new.clear();
            }
            diff
        };
        let Some(added) = gather(&dir, diff.new, &self.halt) else { return Reread::Halted };

        let mut guard = self.lock();
        let state = &mut *guard;
        let mut changed = diff.files || !diff.removed.is_empty() || !added.is_empty();
        state.tree.remove(id, &diff.removed);
        for &(child, attributes, size, modified_ms) in &diff.updated {
            state.tree.update(child, attributes, size);
            state.tree.set_modified(child, modified_ms);
        }
        state.tree.reserve(added.len(), added.iter().map(|a| a.found.name.len()).sum());
        let mut ids: Vec<u32> = Vec::with_capacity(added.len());
        for Added { found, parent, unreadable } in added {
            let parent = parent.map_or(id, |at| ids[at]);
            let child = state.tree.add(parent, &found.name, found.flags(), found.size, found.modified_ms);
            if unreadable {
                state.tree.set_unreadable(child, true);
            }
            ids.push(child);
        }
        changed |= state.tree.set_unreadable(id, unreadable);
        if let Some(meta) = modified {
            state.tree.set_modified(ROOT, unix_ms(meta.last_write_time()));
        }
        if changed || !diff.updated.is_empty() {
            state.version += 1;
        }
        if changed { Reread::Changed } else { Reread::Same }
    }

    /// Thư mục gốc không còn: bỏ cả cây và báo lỗi, để mọi `id` cũ thành "không tìm thấy".
    fn lose_root(&self, error: SfeError) {
        self.emit(|state| {
            state.tree.clear();
            state.version += 1;
            state.phase = Phase::Failed(error);
            Some(state.event())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(name: &str) -> Vec<u16> {
        name.encode_utf16().collect()
    }

    /// Một mục `FILE_NOTIFY_INFORMATION`.
    fn record(next: u32, name: &str) -> Vec<u8> {
        let name: Vec<u8> = wide(name).into_iter().flat_map(u16::to_ne_bytes).collect();
        let mut out: Vec<u8> = [next, 1, name.len() as u32].into_iter().flat_map(u32::to_ne_bytes).collect();
        out.extend(name);
        out
    }

    fn parse(data: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        names(data, |_, name| out.push(String::from_utf16(name).unwrap()));
        out
    }

    #[test]
    fn reads_every_notification() {
        let mut data = record(24, r"a\é.b");
        data.resize(24, 0xff);
        data.extend(record(0, "c"));
        assert_eq!(parse(&data), [r"a\é.b", "c"]);
        // Dữ liệu cụt hoặc sai độ dài không được đọc lố.
        assert_eq!(parse(&data[..30]), [r"a\é.b"]);
        assert_eq!(parse(&data[..14]), Vec::<String>::new());
        assert_eq!(parse(&[]), Vec::<String>::new());
    }

    #[test]
    fn a_batch_keeps_folders_and_has_a_limit() {
        let mut batch = Batch::default();
        assert!(batch.due.is_none());
        for name in [r"a\b\1", r"a\b\2", "3", "4"] {
            batch.add(3, &wide(name));
        }
        let none = Fresh::new;
        assert_eq!(batch.folders, HashMap::from([(wide(r"a\b"), none()), (Vec::new(), none())]));
        assert!(batch.due.is_some());
        for i in 0..MAX_FOLDERS - 2 {
            batch.add(3, &wide(&format!(r"{i}\f")));
        }
        assert!(!batch.too_many());
        for i in 0..100 {
            batch.add(3, &wide(&format!(r"x{i}\f")));
        }
        assert!(batch.too_many());
        assert_eq!(batch.folders.len(), MAX_FOLDERS + 1);
    }

    #[test]
    fn a_batch_remembers_new_names() {
        let mut batch = Batch::default();
        for (action, name) in [(FILE_ACTION_ADDED, r"a\x"), (2, r"a\y"), (4, "z"), (FILE_ACTION_RENAMED_NEW_NAME, "t")] {
            batch.add(action, &wide(name));
        }
        assert_eq!(batch.folders[&wide("a")], Fresh::from([wide("x")]));
        assert_eq!(batch.folders[&Vec::new()], Fresh::from([wide("t")]));
        for i in 0..MAX_FRESH {
            batch.add(FILE_ACTION_ADDED, &wide(&format!("{i}")));
        }
        assert!(batch.too_many());
    }

    #[test]
    fn a_partial_listing_removes_nothing() {
        let mut tree = Tree::new(&wide("r"));
        let file = tree.add(ROOT, &wide("a"), 0, 1, 5);
        let dir = tree.add(ROOT, &wide("d"), DIR, 0, 5);
        let found = |name: &str, dir, size| Found { name: wide(name), dir, attributes: 0, size, modified_ms: 5 };
        let diff = compare(&tree, ROOT, vec![found("a", false, 2)], false, &Fresh::new());
        assert_eq!((diff.updated, diff.files), (vec![(file, 0, 2, 5)], true));
        assert!(diff.removed.is_empty() && diff.new.is_empty());

        // Thư mục đổi thành file cùng tên là gỡ rồi thêm.
        let diff = compare(&tree, ROOT, vec![found("a", false, 1), found("d", false, 3)], true, &Fresh::new());
        assert_eq!(diff.removed, HashSet::from([dir]));
        assert_eq!((diff.new.len(), diff.updated.len(), diff.files), (1, 0, false));
    }

    /// Mở rồi đóng nhiều lần, kể cả khi đang có thông báo tới, không treo và không hỏng bộ nhớ.
    #[test]
    fn closing_a_busy_watch_is_safe() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..200 {
            let mut watch = Watch::open(d.path()).unwrap();
            std::fs::write(d.path().join(format!("{i}")), b"x").unwrap();
            if i % 2 == 0 {
                let signal = Event::new(false);
                assert!(wait(&signal, Some(&watch), Some(Duration::from_secs(5))) == Woken::Changes);
                let mut seen = Vec::new();
                assert!(watch.read(|_, name| seen.push(name.to_vec())).unwrap());
                assert!(seen.contains(&wide(&format!("{i}"))));
            }
        }
    }
}
