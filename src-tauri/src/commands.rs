use std::os::windows::ffi::OsStrExt;
use std::time::Duration;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::ffi::OsString;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::extension::{ExtensionStore, Manifest};
use sfe_core::listing::{ListEvent, Listing, Page, View, Properties};
use sfe_core::path::{MIXED_FOLDERS, exact, is_ambiguous, same_folder};
use sfe_core::places::Drive;
use sfe_core::search::Search;
use sfe_core::settings::{AiSettings, broken_copy, data_dir, load_settings, update_settings};
use sfe_core::theme::{Issue, Theme, load_themes};
use sfe_shell::{LoadedMenu, MenuOutcome, ShellHost, ThumbHost, Details, FindRequest, Props, WinVerb};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::drag_out;
use crate::space::Spaces;

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn inside_zip() -> SfeError {
    SfeError::new(ErrorCode::Unsupported, "Mục nằm trong file ZIP: giải nén trước đã.")
}

/// Một thư mục tạm mới để giải nén vào, mỗi lần một cái nên tên file được giữ nguyên.
fn zip_staging() -> Result<PathBuf, SfeError> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let run = std::env::temp_dir().join("sfe-zip").join(format!("{:x}", std::process::id()));
    let dir = run.join(NEXT.fetch_add(1, Ordering::Relaxed).to_string());
    std::fs::create_dir_all(&dir).map_err(|e| SfeError::from_io(&e))?;
    Ok(dir)
}

/// Giải nén với mật khẩu vừa gõ, nếu có.
fn unzip(archive: &Path, inner: &str, names: &[String], dest: &Path) -> Result<Vec<PathBuf>, SfeError> {
    sfe_core::archive::extract_with(archive, inner, names, dest, crate::zips::password().as_deref(), &Default::default())
}

/// File này nằm trong thư mục tạm của ZIP.
pub(crate) fn is_staged(path: &Path) -> bool {
    path.starts_with(std::env::temp_dir().join("sfe-zip"))
}

/// Nơi bảng file lấy các dòng: một thư mục, hoặc kết quả tìm kiếm.
#[derive(Clone)]
pub enum Source {
    Folder(Arc<Listing>),
    Found(Arc<Search>),
}

impl Source {
    pub fn page(&self, start: u32, len: u32) -> Page {
        match self {
            Source::Folder(listing) => listing.page(start, len),
            Source::Found(search) => search.page(start, len),
        }
    }

    pub fn path_of(&self, id: u32) -> Option<PathBuf> {
        match self {
            Source::Folder(listing) => listing.path_of(id),
            Source::Found(search) => search.path_of(id),
        }
    }

    pub fn ids_in(&self, start: u32, end: u32) -> Vec<u32> {
        match self {
            Source::Folder(listing) => listing.ids_in(start, end),
            Source::Found(search) => search.ids_in(start, end),
        }
    }

    pub fn visible(&self, ids: &[u32]) -> Vec<u32> {
        match self {
            Source::Folder(listing) => listing.visible(ids),
            Source::Found(search) => search.visible(ids),
        }
    }

    pub fn names_of(&self, ids: &[u32]) -> Vec<String> {
        match self {
            Source::Folder(listing) => listing.names_of(ids),
            Source::Found(search) => search.names_of(ids),
        }
    }

    /// Trong kết quả tìm kiếm thì tên không xác định được một mục.
    pub fn ids_of(&self, names: &[String]) -> Vec<u32> {
        match self {
            Source::Folder(listing) => listing.ids_of(names),
            Source::Found(_) => Vec::new(),
        }
    }

    /// Dừng việc đọc của phiên này. Cây mà tìm kiếm dùng thì do `Spaces` lo.
    fn close(&self) {
        match self {
            Source::Folder(listing) => listing.cancel(),
            Source::Found(search) => search.close(),
        }
    }
}

struct Open {
    source: Source,
    /// Số thứ tự của lệnh mở, cấp bởi `Spaces::arrive`; phiên thư mục thì là 0.
    order: u32,
    /// Khung đang mở phiên thư mục này: mỗi khung giữ một thư mục.
    pane: u32,
}

#[derive(Default)]
pub struct Sessions {
    next: AtomicU32,
    open: Mutex<HashMap<u32, Open>>,
    /// Đường dẫn có tên không biểu diễn được bằng Unicode: chuỗi hiện ra -> đường dẫn thật.
    exotic: Mutex<HashMap<String, PathBuf>>,
}

impl Sessions {
    pub fn get(&self, session: u32) -> Result<Source, SfeError> {
        let open = lock(&self.open);
        open.get(&session).map(|open| open.source.clone()).ok_or_else(closed)
    }

    pub fn folder(&self, session: u32) -> Result<Arc<Listing>, SfeError> {
        match self.get(session)? {
            Source::Folder(listing) => Ok(listing),
            Source::Found(_) => Err(closed()),
        }
    }

    pub fn found(&self, session: u32) -> Result<Arc<Search>, SfeError> {
        match self.get(session)? {
            Source::Found(search) => Ok(search),
            Source::Folder(_) => Err(closed()),
        }
    }

    /// Mở một thư mục, thay thư mục đang mở; phiên tìm kiếm vẫn còn.
    pub fn open_folder(&self, pane: u32, dir: &Path, view: View, on_event: impl Fn(ListEvent) + Send + 'static) -> u32 {
        let source = Source::Folder(Listing::watch(dir, view, on_event));
        let mut open = lock(&self.open);
        open.retain(|_, old| {
            let keep = matches!(old.source, Source::Found(_)) || old.pane != pane;
            if !keep {
                old.source.close();
            }
            keep
        });
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        open.insert(id, Open { source, order: 0, pane });
        id
    }

    /// Nhận một phiên tìm kiếm, thay phiên trước; phiên thư mục vẫn còn. `None` nếu đã có phiên
    /// của lệnh mở đến sau `order`.
    pub fn add_found(&self, search: Arc<Search>, order: u32) -> Option<u32> {
        let mut open = lock(&self.open);
        if open.values().any(|other| other.order > order) {
            return None;
        }
        open.retain(|_, old| {
            let keep = matches!(old.source, Source::Folder(_));
            if !keep {
                old.source.close();
            }
            keep
        });
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        open.insert(id, Open { source: Source::Found(search), order, pane: 0 });
        Some(id)
    }

    /// Đóng một phiên. Tìm kiếm thì trả luôn cây, trừ khi đã có lệnh mở khác dùng nó.
    pub fn close(&self, spaces: &Arc<Spaces>, session: u32) {
        let Some(Open { source, order, .. }) = lock(&self.open).remove(&session) else { return };
        source.close();
        if let Source::Found(_) = source {
            spaces.close_own(order);
        }
    }

    fn collect_paths(source: &Source, ids: &[u32]) -> Result<Vec<PathBuf>, SfeError> {
        let paths: Vec<PathBuf> = ids.iter().filter_map(|&id| source.path_of(id)).collect();
        if paths.is_empty() {
            return Err(SfeError::new(ErrorCode::NotFound, "Không tìm thấy mục này."));
        }
        Ok(paths)
    }

    /// Đường dẫn thật của các dòng; giao diện chỉ gửi `id`.
    fn paths(&self, session: u32, ids: &[u32]) -> Result<Vec<PathBuf>, SfeError> {
        Self::collect_paths(&self.get(session)?, ids)
    }

    pub(crate) fn shell_paths(&self, session: u32, ids: &[u32]) -> Result<Vec<PathBuf>, SfeError> {
        let source = self.get(session)?;
        if matches!(&source, Source::Folder(listing) if listing.archive().is_some()) {
            return Err(inside_zip());
        }
        let paths = Self::collect_paths(&source, &source.visible(ids))?;
        refuse_ambiguous(&paths)?;
        Ok(paths)
    }

    /// Đang xem bên trong một file ZIP.
    pub(crate) fn in_zip(&self, session: u32) -> bool {
        matches!(self.get(session), Ok(Source::Folder(listing)) if listing.archive().is_some())
    }

    /// Đường dẫn thật của các mục, để chép và kéo đi. Mục nằm trong ZIP thì giải nén ra thư mục
    /// tạm trước, rồi trả đường dẫn của bản đó.
    pub(crate) fn real_paths(&self, session: u32, ids: &[u32]) -> Result<Vec<PathBuf>, SfeError> {
        let source = self.get(session)?;
        let Source::Folder(listing) = &source else { return self.shell_paths(session, ids) };
        let Some((archive, inner)) = listing.archive() else { return self.shell_paths(session, ids) };
        let names = listing.names_of(&source.visible(ids));
        if names.is_empty() {
            return Err(SfeError::new(ErrorCode::NotFound, "Không tìm thấy mục này."));
        }
        unzip(archive, inner, &names, &zip_staging()?)
    }

    /// Đường dẫn để mở menu của Windows: phải nằm chung một thư mục.
    pub(crate) fn menu_paths(&self, session: u32, ids: &[u32]) -> Result<Vec<PathBuf>, SfeError> {
        let paths = self.shell_paths(session, ids)?;
        if !same_folder(&paths) {
            return Err(SfeError::new(ErrorCode::Unsupported, MIXED_FOLDERS));
        }
        Ok(paths)
    }

    pub(crate) fn remember(&self, path: PathBuf) -> String {
        if let Some(exact) = path.to_str() {
            return exact.to_owned();
        }
        let mut exotic = lock(&self.exotic);
        for ancestor in path.ancestors().take_while(|p| p.to_str().is_none()) {
            exotic.insert(ancestor.to_string_lossy().into_owned(), ancestor.to_path_buf());
        }
        path.to_string_lossy().into_owned()
    }

    pub(crate) fn resolve(&self, shown: &str) -> PathBuf {
        lock(&self.exotic).get(shown).cloned().unwrap_or_else(|| PathBuf::from(shown))
    }
}

fn closed() -> SfeError {
    SfeError::new(ErrorCode::NotFound, "Thư mục này đã đóng.")
}

/// Shell của Windows bỏ dấu chấm, dấu cách ở cuối tên: lệnh Xóa sẽ trúng file khác.
pub(crate) fn refuse_ambiguous(paths: &[PathBuf]) -> Result<(), SfeError> {
    if paths.iter().any(|p| is_ambiguous(p)) {
        return Err(SfeError::new(
            ErrorCode::Unsupported,
            "Tên kết thúc bằng dấu chấm, dấu cách (hoặc là tên thiết bị) nên Windows dễ nhầm sang file khác. App không mở, kéo hay hiện menu cho mục này.",
        ));
    }
    Ok(())
}

/// Đường dẫn sau `--open`. Lệnh trong registry là `--open "%1"`: với gốc ổ đĩa, `\"` cuối bị đọc
/// thành dấu nháy, nên `C:\` đến đây là `C:"`.
fn open_argument(args: impl Iterator<Item = OsString>) -> Option<PathBuf> {
    let asked = args.skip_while(|a| a != "--open").nth(1)?;
    match asked.to_str().and_then(|a| a.strip_suffix('"')) {
        Some(root) => Some(PathBuf::from(format!("{root}\\"))),
        None => Some(PathBuf::from(asked)),
    }
}

#[tauri::command]
pub fn initial_path(sessions: State<'_, Sessions>) -> Initial {
    let asked = open_argument(std::env::args_os());
    let explicit = asked.is_some();
    let path = asked
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("C:\\"));
    Initial { path: sessions.remember(path), explicit }
}

#[derive(Serialize)]
pub struct Initial {
    path: String,
    explicit: bool,
}

/// Đường dẫn ổ đĩa mà không còn là thư mục. Đường dẫn mạng không hỏi: máy kia tắt thì đứng rất lâu.
/// Đường dẫn trên một ổ đĩa, không phải ổ mạng viết kiểu `\\\\máy\\thư mục`.
pub(crate) fn on_a_drive(path: &Path) -> bool {
    matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}

fn gone(paths: Vec<String>, resolve: impl Fn(&str) -> PathBuf) -> Vec<String> {
    paths
        .into_iter()
        .filter(|shown| {
            let path = resolve(shown);
            on_a_drive(&path) && !exact(&path).is_dir()
        })
        .collect()
}

#[tauri::command(async)]
pub fn missing_dirs(sessions: State<'_, Sessions>, paths: Vec<String>) -> Vec<String> {
    gone(paths, |shown| sessions.resolve(shown))
}

/// Cửa sổ mới là một bản app nữa, nên không đụng gì tới phiên của cửa sổ này.
#[tauri::command(async)]
pub fn new_window(sessions: State<'_, Sessions>, path: String) -> Result<(), SfeError> {
    let failed = |e: std::io::Error| SfeError::from_io(&e);
    std::process::Command::new(std::env::current_exe().map_err(failed)?)
        .arg("--open")
        .arg(sessions.resolve(&path))
        .spawn()
        .map(drop)
        .map_err(failed)
}

pub(crate) fn same_place(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    key(a) == key(b)
}

pub(crate) fn add_pin(pins: &mut Vec<PathBuf>, path: PathBuf) -> Result<(), SfeError> {
    // Tên không phải Unicode thì không ghi được vào settings.json.
    if path.to_str().is_none() || !path.is_absolute() {
        return Err(SfeError::new(ErrorCode::Unsupported, "Không lưu được đường dẫn này."));
    }
    if !pins.iter().any(|p| same_place(p, &path)) {
        pins.push(path);
    }
    Ok(())
}

#[tauri::command(async)]
pub fn pin(sessions: State<'_, Sessions>, path: String) -> Result<(), SfeError> {
    let path = sessions.resolve(&path);
    update_settings(&data_dir(), |settings| add_pin(&mut settings.pins, path)).map(drop)
}

/// Đưa mục ghim `path` tới chỗ của `before`.
pub(crate) fn move_pin_to(pins: &mut Vec<PathBuf>, path: &Path, before: &Path) {
    let find = |pins: &[PathBuf], path: &Path| pins.iter().position(|p| same_place(p, path));
    let (Some(from), Some(to)) = (find(pins, path), find(pins, before)) else { return };
    let moved = pins.remove(from);
    pins.insert(to, moved);
}

#[tauri::command(async)]
pub fn move_pin(path: String, before: String) -> Result<(), SfeError> {
    update_settings(&data_dir(), |settings| {
        move_pin_to(&mut settings.pins, Path::new(&path), Path::new(&before));
        Ok(())
    })
    .map(drop)
}

#[tauri::command(async)]
pub fn unpin(path: String) -> Result<(), SfeError> {
    update_settings(&data_dir(), |settings| {
        settings.pins.retain(|p| !same_place(p, Path::new(&path)));
        Ok(())
    })
    .map(drop)
}

/// Đóng tab cuối thì đóng cửa sổ.
#[tauri::command]
pub fn close_window(window: WebviewWindow) -> Result<(), SfeError> {
    window.close().map_err(|e| SfeError::new(ErrorCode::Io, e.to_string()))
}

#[tauri::command]
pub fn minimize_window(window: WebviewWindow) -> Result<(), SfeError> {
    window.minimize().map_err(|e| SfeError::new(ErrorCode::Io, e.to_string()))
}

#[tauri::command]
pub fn toggle_maximize(window: WebviewWindow) -> Result<(), SfeError> {
    let failed = |e: tauri::Error| SfeError::new(ErrorCode::Io, e.to_string());
    if window.is_maximized().map_err(failed)? { window.unmaximize() } else { window.maximize() }.map_err(failed)
}

#[tauri::command]
pub fn is_maximized(window: WebviewWindow) -> bool {
    window.is_maximized().unwrap_or(false)
}

#[tauri::command]
pub fn toggle_fullscreen(window: WebviewWindow) -> Result<(), SfeError> {
    let failed = |e: tauri::Error| SfeError::new(ErrorCode::Io, e.to_string());
    let full = window.is_fullscreen().map_err(failed)?;
    window.set_fullscreen(!full).map_err(failed)
}

/// Đồng bộ để các lần mở chạy đúng thứ tự; việc đọc nằm ở luồng nền.
#[tauri::command]
pub fn open_dir(sessions: State<'_, Sessions>, path: String, view: View, on_event: Channel<ListEvent>, pane: Option<u32>) -> u32 {
    sessions.open_folder(pane.unwrap_or(0), &sessions.resolve(&path), view, move |event| {
        let _ = on_event.send(event);
    })
}

#[tauri::command(async)]
pub fn rows(sessions: State<'_, Sessions>, session: u32, start: u32, len: u32) -> Result<Page, SfeError> {
    Ok(sessions.get(session)?.page(start, len))
}

#[tauri::command(async)]
pub fn set_view(sessions: State<'_, Sessions>, thumbs: State<'_, Arc<ThumbHost>>, session: u32, view: View) -> Result<u64, SfeError> {
    let listing = sessions.folder(session)?;
    if view.key.is_property() {
        // Mỗi file một lần hỏi host, nên thư mục nhiều file thì lâu. File chỉ ở trên mây thì không tải về.
        listing.add_properties(listing.missing_properties().into_iter().map(|(name, at, path)| {
            let cloud = std::fs::symlink_metadata(&path).is_ok_and(|m| sfe_core::listing::is_cloud_only(m.file_attributes()));
            let read = (!cloud).then(|| thumbs.details(&path)).flatten().unwrap_or_default();
            (name, at, Properties { dimensions: read.dimensions, author: read.author })
        }));
    }
    Ok(listing.set_view(view))
}

#[tauri::command]
pub fn row_path(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<String, SfeError> {
    let path = sessions
        .get(session)?
        .path_of(id)
        .ok_or_else(|| SfeError::new(ErrorCode::NotFound, "Không tìm thấy mục này."))?;
    Ok(sessions.remember(path))
}

/// Chạy ngoài luồng chính vì menu đứng chờ người dùng.
#[tauri::command]
pub async fn show_context_menu(
    sessions: State<'_, Sessions>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    ids: Vec<u32>,
) -> Result<MenuOutcome, SfeError> {
    let paths = sessions.menu_paths(session, &ids)?;
    let source = sessions.get(session)?;
    let shell = shell.inner().clone();
    blocking(move || {
        let outcome = shell.show(&paths, None)?;
        // Người dùng đã chọn một lệnh: xem lại các mục này ngay, không chờ Windows báo thay đổi.
        if let (MenuOutcome::Invoked, Source::Found(search)) = (&outcome, &source) {
            ids.iter().for_each(|&id| search.space().refresh(id));
        }
        Ok(outcome)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundFile {
    pub(crate) name: String,
    /// Thư mục chứa.
    pub(crate) folder: String,
    pub(crate) size: u64,
    pub(crate) modified_ms: i64,
    pub(crate) is_folder: bool,
}

#[derive(Serialize)]
pub struct Found {
    pub(crate) files: Vec<FoundFile>,
    /// `false`: hết giờ, còn có thể thiếu.
    pub(crate) complete: bool,
}

/// Tìm bằng bộ tìm kiếm của Windows: trong nội dung file, theo thuộc tính, hoặc trên cả máy.
#[tauri::command]
pub async fn find_windows(sessions: State<'_, Sessions>, query: String, path: Option<String>) -> Result<Found, SfeError> {
    let scope = path.map(|p| sessions.resolve(&p).as_os_str().encode_wide().collect());
    let request = FindRequest { query: sfe_shell::aqs(&query), scope, limit: 500 };
    let exe = std::env::current_exe().map_err(|e| SfeError::from_io(&e))?.with_file_name("sfe-shell-host.exe");
    blocking(move || {
        let (paths, complete) = sfe_shell::find(&exe, &request, Duration::from_secs(45))?;
        let files = paths
            .iter()
            .filter_map(|path| {
                let meta = std::fs::metadata(sfe_core::path::exact(path)).ok()?;
                let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
                Some(FoundFile {
                    name: path.file_name()?.to_string_lossy().into_owned(),
                    folder: path.parent()?.to_string_lossy().into_owned(),
                    size: meta.len(),
                    modified_ms: modified.map_or(0, |d| d.as_millis() as i64),
                    is_folder: meta.is_dir(),
                })
            })
            .collect();
        Ok(Found { files, complete })
    })
    .await
}

#[tauri::command]
pub async fn share_items(sessions: State<'_, Sessions>, shell: State<'_, Arc<ShellHost>>, session: u32, ids: Vec<u32>) -> Result<(), SfeError> {
    let paths = sessions.menu_paths(session, &ids)?;
    let shell = shell.inner().clone();
    blocking(move || shell.verb(WinVerb::Share, &paths)).await
}

#[tauri::command]
pub async fn open_with(sessions: State<'_, Sessions>, shell: State<'_, Arc<ShellHost>>, session: u32, id: u32) -> Result<(), SfeError> {
    let path = sessions.shell_paths(session, &[id])?.remove(0);
    let shell = shell.inner().clone();
    blocking(move || shell.open_with(&path)).await
}

fn send_to_dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\SendTo"))
}

/// Tên các đích trong thư mục SendTo của người dùng.
#[tauri::command(async)]
pub fn send_targets() -> Vec<String> {
    let Some(entries) = send_to_dir().and_then(|d| std::fs::read_dir(d).ok()) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| !n.eq_ignore_ascii_case("desktop.ini"))
        .collect();
    names.sort();
    names
}

#[tauri::command]
pub async fn send_to(sessions: State<'_, Sessions>, shell: State<'_, Arc<ShellHost>>, session: u32, ids: Vec<u32>, target: String) -> Result<(), SfeError> {
    let paths = sessions.menu_paths(session, &ids)?;
    // Chỉ nhận đúng tên đã liệt kê, không nhận đường dẫn tùy ý.
    let dir = send_to_dir().filter(|_| send_targets().contains(&target));
    let target = dir.ok_or_else(|| SfeError::new(ErrorCode::NotFound, "Đích này không còn nữa."))?.join(target);
    let shell = shell.inner().clone();
    blocking(move || shell.send_to(&target, &paths)).await
}

#[tauri::command]
pub async fn show_folder_menu(sessions: State<'_, Sessions>, shell: State<'_, Arc<ShellHost>>, session: u32) -> Result<MenuOutcome, SfeError> {
    let dir = sessions.folder(session)?.dir().to_path_buf();
    let shell = shell.inner().clone();
    blocking(move || shell.background_menu(&dir)).await
}

/// Đẩy ổ tháo lắp hay mở hộp thoại Format của Windows.
#[tauri::command]
pub async fn drive_command(shell: State<'_, Arc<ShellHost>>, path: String, verb: WinVerb) -> Result<(), SfeError> {
    let root = drive_root(&path)?;
    let shell = shell.inner().clone();
    blocking(move || shell.verb(verb, &[root])).await
}

#[tauri::command(async)]
pub fn drive_rename(path: String, label: String) -> Result<(), SfeError> {
    sfe_core::places::set_label(&drive_root(&path)?, &label)
}

/// Chỉ nhận gốc ổ đĩa (`C:\`).
fn drive_root(path: &str) -> Result<PathBuf, SfeError> {
    match path.as_bytes() {
        [letter, b':', b'\\'] if letter.is_ascii_alphabetic() => Ok(PathBuf::from(path)),
        _ => Err(SfeError::new(ErrorCode::Invalid, "Đây không phải ổ đĩa.")),
    }
}

/// Các lệnh của app khác cho menu mà app tự vẽ.
#[tauri::command]
pub async fn menu_load(
    sessions: State<'_, Sessions>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    ids: Vec<u32>,
) -> Result<LoadedMenu, SfeError> {
    let paths = sessions.menu_paths(session, &ids)?;
    let shell = shell.inner().clone();
    blocking(move || shell.load(&paths)).await
}

/// Chạy một lệnh của menu đã nạp. File là file lúc nạp; `ids` chỉ để biết mục nào cần xem lại.
#[tauri::command]
pub async fn menu_run(
    sessions: State<'_, Sessions>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    ids: Vec<u32>,
    token: u32,
    item: u32,
) -> Result<MenuOutcome, SfeError> {
    let source = sessions.get(session)?;
    let shell = shell.inner().clone();
    blocking(move || {
        let outcome = shell.invoke(token, item)?;
        if let (MenuOutcome::Invoked, Source::Found(search)) = (&outcome, &source) {
            ids.iter().for_each(|&id| search.space().refresh(id));
        }
        Ok(outcome)
    })
    .await
}

#[tauri::command]
pub async fn menu_release(shell: State<'_, Arc<ShellHost>>, token: u32) -> Result<(), SfeError> {
    let shell = shell.inner().clone();
    blocking(move || shell.release(token)).await
}

#[tauri::command]
pub async fn file_properties(
    sessions: State<'_, Sessions>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    ids: Vec<u32>,
) -> Result<(), SfeError> {
    let paths = sessions.menu_paths(session, &ids)?;
    let shell = shell.inner().clone();
    blocking(move || shell.properties(&paths)).await
}

/// Lời gọi có thể đứng chờ lâu thì chạy trên luồng riêng, không chiếm luồng phục vụ giao diện.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SfeError> + Send + 'static,
) -> Result<T, SfeError> {
    tauri::async_runtime::spawn_blocking(work).await.unwrap_or_else(|e| Err(SfeError::new(ErrorCode::Io, e.to_string())))
}

/// Bấm đúp một file.
#[tauri::command]
pub async fn open_item(
    sessions: State<'_, Sessions>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    id: u32,
) -> Result<(), SfeError> {
    let inside = sessions.folder(session).ok().and_then(|listing| {
        let (archive, inner) = listing.archive()?.clone();
        Some((archive, inner, listing.names_of(&[id]).pop()?))
    });
    let shell = shell.inner().clone();
    if let Some((archive, inner, name)) = inside {
        // Mở file trong ZIP: giải nén ra thư mục tạm rồi mở bản đó.
        return blocking(move || {
            let made = unzip(&archive, &inner, &[name], &zip_staging()?)?;
            made.first().map_or(Ok(()), |path| shell.open(path))
        })
        .await;
    }
    let path = sessions.shell_paths(session, &[id])?.remove(0);
    blocking(move || shell.open(&path)).await
}

/// Ảnh thu nhỏ hoặc icon thật của một mục; `None` thì giao diện dùng icon của app.
#[tauri::command(async)]
pub fn thumbnail(
    sessions: State<'_, Sessions>,
    thumbs: State<'_, Arc<ThumbHost>>,
    session: u32,
    id: u32,
    size: u32,
    icon_only: bool,
) -> Option<String> {
    let path = sessions.shell_paths(session, &[id]).ok()?.pop()?;
    // Vẽ ảnh thu nhỏ của file chỉ có trên mây là tải nó về.
    let cloud = std::fs::symlink_metadata(&path).is_ok_and(|m| sfe_core::listing::is_cloud_only(m.file_attributes()));
    thumbs.image(&path, size.clamp(16, 256) as i32, icon_only || cloud)
}

/// Kích thước ảnh và tác giả; `None` với file chỉ có trên mây vì đọc là tải về.
#[tauri::command(async)]
pub fn item_details(
    sessions: State<'_, Sessions>,
    thumbs: State<'_, Arc<ThumbHost>>,
    session: u32,
    id: u32,
) -> Option<Details> {
    let path = sessions.shell_paths(session, &[id]).ok()?.pop()?;
    let cloud = std::fs::symlink_metadata(&path).is_ok_and(|m| sfe_core::listing::is_cloud_only(m.file_attributes()));
    (!cloud).then(|| thumbs.details(&path)).flatten()
}

#[tauri::command(async)]
pub fn item_props(sessions: State<'_, Sessions>, thumbs: State<'_, Arc<ThumbHost>>, session: u32, id: u32) -> Option<Props> {
    let path = sessions.shell_paths(session, &[id]).ok()?.pop()?;
    let cloud = std::fs::symlink_metadata(&path).is_ok_and(|m| sfe_core::listing::is_cloud_only(m.file_attributes()));
    (!cloud).then(|| thumbs.props(&path)).flatten()
}

#[tauri::command(async)]
pub fn set_item_props(sessions: State<'_, Sessions>, thumbs: State<'_, Arc<ThumbHost>>, session: u32, id: u32, props: Props) -> Result<(), SfeError> {
    let path = sessions.shell_paths(session, &[id])?.remove(0);
    thumbs.set_props(&path, props)
}

#[tauri::command(async)]
pub fn office_text(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<String, SfeError> {
    let path = sessions.shell_paths(session, &[id])?.remove(0);
    sfe_core::office::text(&path)
}

#[tauri::command(async)]
pub fn find_prefix(sessions: State<'_, Sessions>, session: u32, prefix: String, from: u32) -> Result<Option<u32>, SfeError> {
    Ok(sessions.folder(session)?.find_prefix(&prefix, from))
}

/// Tổng dung lượng một thư mục của danh sách; `None` khi phiên đã đóng hay đang ở trong ZIP.
#[tauri::command]
pub async fn folder_size(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<Option<u64>, SfeError> {
    let listing = sessions.folder(session)?;
    if listing.archive().is_some() {
        return Ok(None);
    }
    let Some(path) = listing.path_of(id) else { return Ok(None) };
    blocking(move || Ok(sfe_core::foldersize::folder_size(&path, || listing.is_cancelled()))).await
}

#[tauri::command(async)]
pub fn size_of(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<Option<u64>, SfeError> {
    Ok(sessions.folder(session)?.size_of(&ids))
}

#[tauri::command(async)]
pub fn find_ids(sessions: State<'_, Sessions>, session: u32, names: Vec<String>) -> Result<Vec<u32>, SfeError> {
    Ok(sessions.get(session)?.ids_of(&names))
}

#[tauri::command(async)]
pub fn ids_in(sessions: State<'_, Sessions>, session: u32, start: u32, end: u32) -> Result<Vec<u32>, SfeError> {
    Ok(sessions.get(session)?.ids_in(start, end))
}

#[tauri::command(async)]
pub fn visible_ids(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<Vec<u32>, SfeError> {
    Ok(sessions.get(session)?.visible(&ids))
}

#[tauri::command(async)]
pub fn names_of(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<Vec<String>, SfeError> {
    Ok(sessions.get(session)?.names_of(&ids))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub kind: &'static str,
    pub name: String,
    pub path: String,
}

#[derive(Serialize)]
pub struct Pinned {
    pub name: String,
    pub path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Places {
    pub folders: Vec<Folder>,
    pub pinned: Vec<Pinned>,
    pub drives: Vec<Drive>,
    pub wsl: Vec<Pinned>,
}

/// Các bản Linux cho cột trái; hai bản riêng của Docker không để người dùng xem.
fn wsl(distros: Vec<String>) -> Vec<Pinned> {
    distros
        .into_iter()
        .filter(|name| !name.starts_with("docker-desktop"))
        .map(|name| Pinned { path: format!(r"\\wsl.localhost\{name}"), name })
        .collect()
}

#[tauri::command(async)]
pub fn places(app: AppHandle) -> Places {
    let resolver = app.path();
    let known = [
        ("downloads", "Tải xuống", resolver.download_dir()),
        ("documents", "Tài liệu", resolver.document_dir()),
        ("desktop", "Màn hình nền", resolver.desktop_dir()),
        ("pictures", "Ảnh", resolver.picture_dir()),
        ("music", "Nhạc", resolver.audio_dir()),
        ("videos", "Video", resolver.video_dir()),
        ("onedrive", "OneDrive", std::env::var_os("OneDrive").map(PathBuf::from).ok_or(tauri::Error::UnknownPath)),
        ("home", "Thư mục người dùng", resolver.home_dir()),
    ];
    let folders = known
        .into_iter()
        .filter_map(|(kind, name, found)| {
            let path = found.ok().filter(|p| p.is_dir())?;
            Some(Folder { kind, name: name.into(), path: path.to_string_lossy().into_owned() })
        })
        .collect();
    let pinned = load_settings(&data_dir())
        .pins
        .into_iter()
        .map(|path| {
            let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
            Pinned { name, path: path.to_string_lossy().into_owned() }
        })
        .collect();
    Places { folders, pinned, drives: sfe_core::places::drives(), wsl: wsl(sfe_shell::paths::wsl_distros()) }
}

#[tauri::command]
pub fn extension_problems(store: State<'_, Arc<ExtensionStore>>) -> Vec<Problem> {
    store.problems().iter().map(|(dir, issues)| Problem::new(dir, issues.clone())).collect()
}

#[tauri::command(async)]
pub fn start_drag(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
) -> Result<&'static str, SfeError> {
    drag_out::start(window, sessions.real_paths(session, &ids)?)
}

#[derive(Serialize)]
pub struct Problem {
    file: String,
    issues: Vec<Issue>,
}

impl Problem {
    fn new(file: &Path, issues: Vec<Issue>) -> Self {
        Self { file: file.display().to_string(), issues }
    }
}

#[derive(Serialize)]
pub struct ThemeList {
    selected: String,
    themes: Vec<Theme>,
    problems: Vec<Problem>,
}

#[tauri::command(async)]
pub fn themes() -> ThemeList {
    let dir = data_dir();
    let set = load_themes(&dir.join("themes"));
    ThemeList {
        selected: load_settings(&dir).theme,
        themes: set.themes,
        problems: set.problems.into_iter().map(|(file, issues)| Problem::new(&file, issues)).collect(),
    }
}

#[tauri::command(async)]
pub fn set_theme(id: String) -> Result<(), SfeError> {
    update_settings(&data_dir(), |settings| {
        settings.theme = id;
        Ok(())
    })
    .map(drop)
}

#[tauri::command]
pub fn viewer_for(store: State<'_, Arc<ExtensionStore>>, ext: String) -> Option<Manifest> {
    store.viewer_for(&ext).cloned()
}

/// Một đoạn của file đang chọn, cho khung xem. Trả bytes thô, không qua JSON.
fn read_at(path: &Path, offset: u64, len: u32) -> Result<Vec<u8>, SfeError> {
    const MAX_READ: u32 = 4 * 1024 * 1024;
    if len > MAX_READ {
        return Err(SfeError::new(ErrorCode::TooLarge, "Đọc quá nhiều trong một lần."));
    }
    let failed = |e: std::io::Error| SfeError::from_io(&e);
    let mut file = File::open(path).map_err(failed)?;
    file.seek(SeekFrom::Start(offset)).map_err(failed)?;
    let mut bytes = Vec::new();
    file.take(len.into()).read_to_end(&mut bytes).map_err(failed)?;
    Ok(bytes)
}

#[tauri::command(async)]
pub fn read_range(
    sessions: State<'_, Sessions>,
    session: u32,
    id: u32,
    offset: u64,
    len: u32,
) -> Result<tauri::ipc::Response, SfeError> {
    let path = sessions.paths(session, &[id])?.remove(0);
    read_at(&path, offset, len).map(tauri::ipc::Response::new)
}

/// Thêm một thư mục cho AI đọc. Chỉ nhận đường dẫn đầy đủ của thư mục đang tồn tại.
fn add_root(roots: &mut Vec<PathBuf>, path: &str) -> Result<(), SfeError> {
    let typed = PathBuf::from(path.trim().replace('/', "\\"));
    if !typed.is_absolute() || !typed.is_dir() {
        return Err(SfeError::new(ErrorCode::NotFound, "Không tìm thấy thư mục này. Cần đường dẫn đầy đủ."));
    }
    let key = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    if !roots.iter().any(|r| key(r) == key(&typed)) {
        roots.push(typed);
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiView {
    enabled: bool,
    roots: Vec<String>,
    mcp_command: String,
    /// Bản `settings.json` hỏng đã được giữ lại.
    broken: Option<String>,
}

fn ai_view(ai: AiSettings) -> AiView {
    let exe = std::env::current_exe().unwrap_or_default();
    AiView {
        enabled: ai.enabled,
        roots: ai.roots.iter().map(|r| r.to_string_lossy().into_owned()).collect(),
        mcp_command: exe.with_file_name("sfe.exe").to_string_lossy().into_owned(),
        broken: broken_copy(&data_dir()).map(|p| p.display().to_string()),
    }
}

/// Đọc, sửa rồi ghi phần AI của cài đặt.
fn change_ai(change: impl FnOnce(&mut AiSettings) -> Result<(), SfeError>) -> Result<AiView, SfeError> {
    update_settings(&data_dir(), |settings| change(&mut settings.ai)).map(|settings| ai_view(settings.ai))
}

#[tauri::command]
pub fn ai_settings() -> AiView {
    ai_view(load_settings(&data_dir()).ai)
}

#[tauri::command]
pub fn set_ai_enabled(enabled: bool) -> Result<AiView, SfeError> {
    change_ai(|ai| {
        ai.enabled = enabled;
        Ok(())
    })
}

#[tauri::command]
pub fn add_ai_root(path: String) -> Result<AiView, SfeError> {
    change_ai(|ai| add_root(&mut ai.roots, &path))
}

#[tauri::command]
pub fn remove_ai_root(path: String) -> Result<AiView, SfeError> {
    change_ai(|ai| {
        ai.roots.retain(|r| r.to_string_lossy() != path);
        Ok(())
    })
}

#[tauri::command]
pub fn close_dir(sessions: State<'_, Sessions>, spaces: State<'_, Arc<Spaces>>, session: u32) {
    sessions.close(&spaces, session);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[test]
    fn drive_root_from_the_registry_command_is_repaired() {
        let asked = |args: &[&str]| open_argument(args.iter().map(OsString::from));
        // `"app.exe" --open "%1"` với `C:\` đến app thành `C:"`.
        assert_eq!(asked(&["app", "--open", "C:\""]), Some(PathBuf::from("C:\\")));
        assert_eq!(asked(&["app", "--open", "D:\\a b"]), Some(PathBuf::from("D:\\a b")));
        assert_eq!(asked(&["app"]), None);
    }

    #[test]
    fn folder_with_invalid_unicode_name_can_be_reopened() {
        let sessions = Sessions::default();
        let real = PathBuf::from("C:\\x").join(OsString::from_wide(&[0x61, 0xD800]));
        let shown = sessions.remember(real.clone());
        assert_eq!(sessions.resolve(&shown), real);
        assert_eq!(sessions.resolve("C:\\Users"), PathBuf::from("C:\\Users"));
    }

    #[test]
    fn remember_also_remembers_exotic_ancestors() {
        let sessions = Sessions::default();
        let grand = PathBuf::from("C:\\x").join(OsString::from_wide(&[0x61, 0xD800]));
        let parent = grand.join(OsString::from_wide(&[0x62, 0xD801]));
        let leaf = parent.join("sub");
        let shown = sessions.remember(leaf.clone());
        assert_eq!(sessions.resolve(&shown), leaf);
        assert_eq!(sessions.resolve(&parent.to_string_lossy()), parent);
        assert_eq!(sessions.resolve(&grand.to_string_lossy()), grand);
        assert_eq!(sessions.resolve("C:\\x"), PathBuf::from("C:\\x"));
    }

    #[test]
    fn shell_paths_ignores_filtered_items() {
        let d = tempfile::tempdir().unwrap();
        for name in ["alpha.txt", "beta.txt"] {
            std::fs::write(d.path().join(name), "x").unwrap();
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let listing = Listing::open(d.path(), View::default(), move |e| {
            let _ = tx.send(e);
        });
        while !matches!(rx.recv().unwrap(), ListEvent::Done { .. } | ListEvent::Failed { .. }) {}
        let rows = listing.page(0, 9).rows;
        let alpha = rows.iter().find(|r| r.name == "alpha.txt").unwrap().id;
        let beta = rows.iter().find(|r| r.name == "beta.txt").unwrap().id;
        listing.set_view(View { filter: "alpha".into(), ..View::default() });

        let sessions = Sessions::default();
        lock(&sessions.open).insert(1, Open { source: Source::Folder(listing), order: 0, pane: 0 });

        let err = sessions.shell_paths(1, &[beta]).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
        assert_eq!(err.message, "Không tìm thấy mục này.");

        let kept = sessions.shell_paths(1, &[alpha, beta]).unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].file_name().unwrap(), "alpha.txt");

        assert!(sessions.paths(1, &[beta]).is_ok());
    }

    #[test]
    fn items_inside_a_zip_are_copied_out_to_real_files() {
        let d = tempfile::tempdir().unwrap();
        let folder = d.path().join("thu");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("a.txt"), "nội dung").unwrap();
        let zip = d.path().join("g.zip");
        sfe_core::archive::compress(&[folder], &zip).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let listing = Listing::open(&zip.join("thu"), View::default(), move |e| {
            let _ = tx.send(e);
        });
        while !matches!(rx.recv().unwrap(), ListEvent::Done { .. } | ListEvent::Failed { .. }) {}
        let id = listing.page(0, 9).rows[0].id;
        let sessions = Sessions::default();
        lock(&sessions.open).insert(1, Open { source: Source::Folder(listing), order: 0, pane: 0 });

        let first = sessions.real_paths(1, &[id]).unwrap();
        assert_eq!(first[0].file_name().unwrap(), "a.txt");
        assert_eq!(std::fs::read_to_string(&first[0]).unwrap(), "nội dung");
        // Lần chép sau vẫn giữ đúng tên, không thành "a (2).txt".
        let second = sessions.real_paths(1, &[id]).unwrap();
        assert_eq!(second[0].file_name().unwrap(), "a.txt");
        assert_ne!(first, second);
        assert!(sessions.shell_paths(1, &[id]).is_err());
    }

    #[test]
    fn pins_move_to_where_they_are_dropped() {
        let mut pins: Vec<PathBuf> = ["C:\\a", "C:\\b", "C:\\c"].map(PathBuf::from).into();
        move_pin_to(&mut pins, Path::new("C:\\c"), Path::new("C:\\a"));
        assert_eq!(pins, ["C:\\c", "C:\\a", "C:\\b"].map(PathBuf::from));
        move_pin_to(&mut pins, Path::new("C:\\c"), Path::new("C:\\b"));
        assert_eq!(pins, ["C:\\a", "C:\\b", "C:\\c"].map(PathBuf::from));
        move_pin_to(&mut pins, Path::new("C:\\x"), Path::new("C:\\b"));
        assert_eq!(pins.len(), 3);
    }

    #[test]
    fn shell_actions_refuse_names_windows_would_misread() {
        let d = tempfile::tempdir().unwrap();
        for name in ["note.txt", "note.txt."] {
            std::fs::write(format!(r"\\?\{}\{name}", d.path().display()), "x").unwrap();
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let listing = Listing::open(d.path(), View::default(), move |e| {
            let _ = tx.send(e);
        });
        while !matches!(rx.recv().unwrap(), ListEvent::Done { .. } | ListEvent::Failed { .. }) {}
        let sessions = Sessions::default();
        let rows = listing.page(0, 9).rows;
        lock(&sessions.open).insert(1, Open { source: Source::Folder(listing), order: 0, pane: 0 });
        for row in &rows {
            assert!(sessions.paths(1, &[row.id]).is_ok());
            assert_eq!(sessions.shell_paths(1, &[row.id]).is_ok(), row.name == "note.txt", "{}", row.name);
        }
        let all: Vec<u32> = rows.iter().map(|r| r.id).collect();
        assert!(sessions.shell_paths(1, &all).is_err());
    }

    #[test]
    fn docker_distributions_are_not_listed() {
        let listed = wsl(vec!["docker-desktop".into(), "Ubuntu".into(), "docker-desktop-data".into()]);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].path, r"\\wsl.localhost\Ubuntu");
    }

    #[test]
    fn pins_are_absolute_and_listed_once() {
        let mut pins = Vec::new();
        add_pin(&mut pins, "C:\\A".into()).unwrap();
        add_pin(&mut pins, "c:\\a\\".into()).unwrap();
        assert!(add_pin(&mut pins, "tương đối".into()).is_err());
        assert_eq!(pins, [PathBuf::from("C:\\A")]);
    }

    #[test]
    fn only_local_folders_can_be_reported_gone() {
        let d = tempfile::tempdir().unwrap();
        let here = d.path().to_str().unwrap().to_owned();
        let missing = format!("{here}\\không-có");
        let asked = vec![here, missing.clone(), r"\\máy-không-có\chia-sẻ".into()];
        assert_eq!(gone(asked, |s| PathBuf::from(s)), [missing]);
    }

    #[test]
    fn add_root_accepts_real_folders_once() {
        let d = tempfile::tempdir().unwrap();
        let typed = d.path().to_str().unwrap().replace('\\', "/");
        let mut roots = Vec::new();
        add_root(&mut roots, &typed).unwrap();
        add_root(&mut roots, &d.path().to_str().unwrap().to_uppercase()).unwrap();
        assert_eq!(roots.len(), 1);
        assert!(!roots[0].to_str().unwrap().contains('/'));
        std::fs::write(d.path().join("a.txt"), "").unwrap();
        for bad in ["relative\\dir", "C:\\không-có-thư-mục-này", d.path().join("a.txt").to_str().unwrap(), ""] {
            assert!(add_root(&mut roots, bad).is_err(), "{bad}");
        }
        assert_eq!(roots.len(), 1);
    }

    #[test]
    fn read_at_returns_a_slice_and_refuses_oversized_requests() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("a.txt");
        std::fs::write(&file, "0123456789").unwrap();
        assert_eq!(read_at(&file, 2, 3).unwrap(), b"234");
        assert_eq!(read_at(&file, 8, 100).unwrap(), b"89");
        assert!(read_at(&file, 50, 10).unwrap().is_empty());
        assert!(read_at(&file, 0, 4 * 1024 * 1024 + 1).is_err());
        assert!(read_at(d.path(), 0, 1).is_err());
    }
}
