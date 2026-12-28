//! Lệnh thao tác file: đổi `id` ra đường dẫn, chạy trong tiến trình phụ, ghi nhật ký để hoàn tác.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sfe_core::archive::{Job, add, compress_with, extract_other, extract_with, is_other_archive};
use sfe_core::cleanup;
use sfe_core::clipboard;
use sfe_core::recycle::{self, Trashed};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::{Done, FileOp, Journal, Report, Undo, free_name, plan_paste, MoveItem, plan_rename_list, plan_rename_many, plan_undo, stamp};
use sfe_core::path::{exact, long, plain};
use sfe_shell::{OpRequest, new_templates, run_op};
use tauri::{State, WebviewWindow};

use crate::commands::{Sessions, Source, blocking, lock, refuse_ambiguous};
use crate::manage::{Duplicates, chosen_copies};
use crate::space::Spaces;

/// Nhật ký dùng chung và chỗ của tiến trình phụ.
pub struct Files {
    exe: PathBuf,
    journal: Arc<Mutex<Journal>>,
    /// Hoàn tác chạy lần lượt: lệnh sau chỉ xét được khi lệnh trước đã làm xong.
    undoing: Arc<Mutex<()>>,
}

impl Files {
    pub fn new(exe: PathBuf) -> Self {
        Self { exe, journal: Arc::default(), undoing: Arc::default() }
    }

    pub(crate) fn journal(&self) -> Arc<Mutex<Journal>> {
        self.journal.clone()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpSummary {
    pub message: String,
    /// Tên các mục mới nằm trong thư mục đích, để giao diện chọn chúng.
    pub names: Vec<String>,
    pub undoable: bool,
}

impl OpSummary {
    fn only(message: &str) -> Self {
        Self { message: message.into(), names: Vec::new(), undoable: false }
    }
}

#[derive(Clone, Copy)]
enum Verb {
    Delete,
    Copy,
    Move,
    Rename,
    Create,
    Redo,
}

fn result_of(done: &Done) -> &Path {
    match done {
        Done::Renamed { to, .. } | Done::Copied { to, .. } | Done::Moved { to, .. } => to,
        Done::Created { path, .. } => path,
        Done::Deleted { from, .. } => from,
    }
}

/// Câu báo, các phần nối bằng dấu "·".
fn sentence(parts: &[(u32, String)], first: String) -> String {
    let rest = parts.iter().filter(|(n, _)| *n > 0).map(|(_, text)| text.clone());
    std::iter::once(first).chain(rest).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
}

fn summarize(report: &Report, verb: Verb, dest: Option<&Path>) -> OpSummary {
    // Mục nằm trong một thư mục cũng vừa được xử lý thì không đếm riêng.
    let top: Vec<&Done> = report
        .done
        .iter()
        .filter(|d| {
            let path = result_of(d);
            !report.done.iter().any(|o| path != result_of(o) && path.starts_with(result_of(o)))
        })
        .collect();
    let permanent = top.iter().filter(|d| matches!(d, Done::Deleted { bin: None, .. })).count();
    let replaced = report
        .done
        .iter()
        .filter(|d| matches!(d, Done::Copied { replaced: true, .. } | Done::Moved { replaced: true, .. }))
        .count() as u32;
    let count = top.len();
    let mut message = match verb {
        _ if count == 0 => String::new(),
        Verb::Delete if permanent == count => format!("Đã xóa vĩnh viễn {count} mục, không hoàn tác được"),
        Verb::Delete => format!("Đã xóa {count} mục"),
        Verb::Copy => format!("Đã chép {count} mục"),
        Verb::Move => format!("Đã chuyển {count} mục"),
        Verb::Rename => "Đã đổi tên".into(),
        Verb::Create => "Đã tạo mục mới".into(),
        Verb::Redo => "Đã làm lại".into(),
    };
    if let Some(error) = &report.error {
        message = sentence(&[(1, error.message.clone())], message);
    } else if report.aborted {
        message = sentence(&[(1, "Đã hủy".into())], message);
    }
    message = sentence(&[(replaced, format!("{replaced} mục đã ghi đè không khôi phục được"))], message);
    let names = dest.map_or_else(Vec::new, |dest| {
        top.iter()
            .map(|d| result_of(d))
            .filter(|p| p.parent().is_some_and(|dir| same_path(dir, dest)))
            .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
            .collect()
    });
    OpSummary { message, names, undoable: top.len() > permanent }
}

/// Xóa, đổi tên, di chuyển không xong: chương trình nào đang giữ các file còn lại.
fn held_by(ops: &[FileOp], done: &[Done]) -> Vec<String> {
    let left: Vec<PathBuf> = ops
        .iter()
        .flat_map(|op| match op {
            FileOp::Rename { path, .. } => vec![path.clone()],
            FileOp::Delete { paths } | FileOp::Destroy { paths } => paths.clone(),
            FileOp::Move { items } => items.iter().map(|i| i.from.clone()).collect(),
            _ => Vec::new(),
        })
        .filter(|item| !done.iter().any(|d| match d {
            Done::Renamed { from, .. } | Done::Moved { from, .. } | Done::Deleted { from, .. } => same_path(from, item),
            _ => false,
        }))
        .collect();
    sfe_shell::holders(&left)
}

/// Chạy một lệnh và ghi nhật ký những gì đã xong. Không giữ khóa nhật ký trong lúc chạy.
fn execute(
    journal: &Mutex<Journal>,
    ops: Vec<FileOp>,
    verb: Verb,
    dest: Option<&Path>,
    run: impl FnOnce(&OpRequest) -> Result<Report, SfeError>,
) -> Result<OpSummary, SfeError> {
    let request = OpRequest { ops, owner: 0, recycle_only: false, silent: false };
    let report = run(&request)?;
    let mut summary = summarize(&report, verb, dest);
    let held = held_by(&request.ops, &report.done);
    if !held.is_empty() {
        summary.message = sentence(&[(1, format!("Đang được giữ bởi: {}", held.join(", ")))], summary.message);
    }
    // Xóa vĩnh viễn không hoàn tác được: để Ctrl Z vẫn là lệnh trước đó.
    if !matches!(request.ops.first(), Some(FileOp::Destroy { .. })) {
        lock(journal).record(request.ops, report.done);
    }
    Ok(summary)
}

/// Cùng một chỗ, kể cả khi một bên viết bằng tên ngắn kiểu `RUNNER~1`.
fn same_path(a: &Path, b: &Path) -> bool {
    // Mục không còn trên đĩa thì không mở rộng được: so như đang viết.
    let key = |p: &Path| {
        let p = long(p).unwrap_or_else(|| p.to_path_buf());
        plain(&p).to_string_lossy().trim_end_matches('\\').to_lowercase()
    };
    key(a) == key(b)
}

/// Số mục được yêu cầu mà Windows không báo đã làm: bị bỏ qua trong hộp thoại, bị chặn, hay đã mất.
fn missing(ops: &[FileOp], done: &[Done]) -> u32 {
    let asked: Vec<&Path> = ops
        .iter()
        .flat_map(|op| match op {
            FileOp::Rename { path, .. } => vec![path.as_path()],
            FileOp::Delete { paths } | FileOp::Destroy { paths } => paths.iter().map(PathBuf::as_path).collect(),
            FileOp::Move { items } => items.iter().map(|i| i.from.as_path()).collect(),
            _ => Vec::new(),
        })
        .collect();
    let did: Vec<&Path> = done
        .iter()
        .map(|d| match d {
            Done::Renamed { from, .. } | Done::Moved { from, .. } | Done::Deleted { from, .. } => from.as_path(),
            d => result_of(d),
        })
        .collect();
    // Mỗi việc đã làm chỉ trả cho một mục được yêu cầu.
    let mut used = vec![false; did.len()];
    asked
        .iter()
        .filter(|item| match (0..did.len()).find(|&i| !used[i] && same_path(did[i], item)) {
            Some(i) => {
                used[i] = true;
                false
            }
            None => true,
        })
        .count() as u32
}

/// Hoàn tác lệnh mới nhất. Bản thân việc hoàn tác không vào nhật ký. `view`: thư mục đang xem, chỉ
/// tên của mục nằm trong đó được trả về để giao diện chọn.
fn undo_last(
    journal: &Mutex<Journal>,
    undoing: &Mutex<()>,
    view: Option<&Path>,
    run: impl FnOnce(&OpRequest) -> Result<Report, SfeError>,
) -> Result<OpSummary, SfeError> {
    let _turn = lock(undoing);
    let Some((ran, done)) = lock(journal).take() else {
        return Ok(OpSummary::only("Không còn gì để hoàn tác"));
    };
    let Undo { ops, skipped, overwritten, permanent } = plan_undo(&done);
    let (mut first, mut names, mut left) = (String::new(), Vec::new(), 0);
    let mut clean = skipped == 0 && overwritten == 0 && permanent == 0;
    if !ops.is_empty() {
        let request = OpRequest { ops, owner: 0, recycle_only: true, silent: false };
        let report = run(&request)?;
        left = missing(&request.ops, &report.done);
        clean = clean && left == 0 && report.error.is_none() && !report.aborted;
        first = match &report.error {
            Some(error) => format!("Hoàn tác gặp lỗi: {}", error.message),
            None if report.aborted => "Đã dừng hoàn tác".into(),
            None if report.done.is_empty() && left > 0 => String::new(),
            None => "Đã hoàn tác".into(),
        };
        names = report
            .done
            .iter()
            .filter(|d| !matches!(d, Done::Deleted { .. }))
            .map(result_of)
            .filter(|p| p.parent().zip(view).is_some_and(|(dir, view)| same_path(dir, view)))
            .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
            .collect();
    }
    // Chỉ làm lại được khi hoàn tác trọn vẹn; nửa vời thì làm lại dễ sai chỗ.
    if clean {
        lock(journal).redo_push(ran);
    }
    let message = sentence(
        &[
            (left, format!("{left} mục chưa hoàn tác được")),
            (skipped, format!("Bỏ qua {skipped} mục đã thay đổi")),
            (overwritten, format!("{overwritten} mục đã ghi đè không khôi phục được")),
            (permanent, format!("{permanent} mục đã xóa vĩnh viễn")),
        ],
        first,
    );
    Ok(OpSummary { message, names, undoable: false })
}

/// Chạy lại lệnh vừa hoàn tác.
fn redo_last(
    journal: &Mutex<Journal>,
    undoing: &Mutex<()>,
    view: Option<&Path>,
    run: impl FnOnce(&OpRequest) -> Result<Report, SfeError>,
) -> Result<OpSummary, SfeError> {
    let _turn = lock(undoing);
    let Some(ops) = lock(journal).redo_pop() else {
        return Ok(OpSummary::only("Không còn gì để làm lại"));
    };
    let request = OpRequest { ops, owner: 0, recycle_only: false, silent: false };
    let report = run(&request)?;
    let mut summary = summarize(&report, Verb::Redo, view);
    summary.message = match &report.error {
        Some(error) => format!("Làm lại gặp lỗi: {}", error.message),
        None if report.done.is_empty() => String::new(),
        None => "Đã làm lại".into(),
    };
    lock(journal).replayed(request.ops, report.done);
    Ok(summary)
}

/// Kéo thả không giữ phím nào: cùng ổ thì dời, khác ổ thì chép, như File Explorer.
/// Việc người dùng chọn khi thả bằng chuột phải.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DropEffect {
    Copy,
    Move,
    Link,
}

fn moves(paths: &[PathBuf], dest: &Path, ctrl: bool, shift: bool) -> bool {
    let volume = |p: &Path| plain(p).components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase());
    !ctrl && (shift || paths.iter().all(|p| volume(p) == volume(dest)))
}

/// Tạo lối tắt trong `dir` trỏ tới từng mục; Ctrl Z xóa được.
fn link_into(journal: &Mutex<Journal>, paths: &[PathBuf], dir: &Path) -> Result<OpSummary, SfeError> {
    let mut made = Vec::new();
    for target in paths {
        let Some(name) = target.file_name() else { continue };
        let link = dir.join(free_name(dir, &format!("{} - Lối tắt", name.to_string_lossy()), ".lnk"));
        if let Err(e) = sfe_shell::paths::create_shortcut(&plain(target), &link) {
            created(journal, &made, String::new());
            return Err(e);
        }
        made.push(link);
    }
    Ok(created(journal, &made, format!("Đã tạo {} lối tắt", made.len())))
}

/// Dán những gì đang có trên clipboard vào `dest`. Trả thêm: có cần xóa clipboard không.
fn paste(
    journal: &Mutex<Journal>,
    held: Option<(Vec<PathBuf>, bool)>,
    dest: &Path,
    run: impl FnOnce(&OpRequest) -> Result<Report, SfeError>,
) -> Result<(OpSummary, bool), SfeError> {
    let Some((paths, cut)) = held.filter(|(paths, _)| !paths.is_empty()) else {
        return Ok((OpSummary::only("Không có gì để dán"), false));
    };
    refuse_ambiguous(&paths)?;
    let ops = plan_paste(paths, dest, cut);
    if ops.is_empty() {
        return Ok((OpSummary::only("Các mục đã ở sẵn trong thư mục này"), false));
    }
    let mut complete = false;
    let verb = if cut { Verb::Move } else { Verb::Copy };
    let summary = execute(journal, ops, verb, Some(dest), |request| {
        let report = run(request)?;
        complete = !report.aborted && report.error.is_none() && !report.done.is_empty();
        Ok(report)
    })?;
    Ok((summary, cut && complete))
}

/// Chạy trong tiến trình phụ, hộp thoại của Windows lấy cửa sổ app làm chủ.
fn runner(exe: PathBuf, window: &WebviewWindow) -> impl FnOnce(&OpRequest) -> Result<Report, SfeError> + Send + 'static {
    let owner = window.hwnd().map_or(0, |h| h.0 as isize);
    move |request| {
        let request = OpRequest { ops: request.ops.clone(), owner, ..*request };
        run_op(&exe, &request)
    }
}

/// Thư mục đang mở. Kết quả tìm kiếm không phải một thư mục nên bị từ chối.
fn folder_of(sessions: &Sessions, session: u32) -> Result<PathBuf, SfeError> {
    let listing = sessions.folder(session)?;
    if listing.archive().is_some() {
        return Err(crate::commands::inside_zip());
    }
    let dir = plain(listing.dir());
    refuse_ambiguous(std::slice::from_ref(&dir))?;
    Ok(dir)
}

/// Kết quả tìm kiếm: xem lại các mục vừa đụng tới, không chờ Windows báo thay đổi.
fn refresh(source: &Source, ids: &[u32]) {
    if let Source::Found(search) = source {
        ids.iter().for_each(|&id| search.space().refresh(id));
    }
}

#[tauri::command]
pub async fn file_delete(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
) -> Result<OpSummary, SfeError> {
    let paths = sessions.shell_paths(session, &ids)?;
    let source = sessions.get(session)?;
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), &window));
    blocking(move || {
        let summary = execute(&journal, vec![FileOp::Delete { paths }], Verb::Delete, None, run)?;
        refresh(&source, &ids);
        Ok(summary)
    })
    .await
}

#[tauri::command]
pub async fn space_delete(
    window: WebviewWindow,
    files: State<'_, Files>,
    spaces: State<'_, Arc<Spaces>>,
    session: u32,
    id: u32,
) -> Result<OpSummary, SfeError> {
    let spaces = spaces.inner().clone();
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), &window));
    blocking(move || {
        let (space, path) = spaces.target(session, id)?;
        let summary = execute(&journal, vec![FileOp::Delete { paths: vec![path] }], Verb::Delete, None, run)?;
        space.refresh(id);
        Ok(summary)
    })
    .await
}

#[tauri::command(async)]
pub fn file_clipboard(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>, cut: bool) -> Result<(), SfeError> {
    if cut && sessions.in_zip(session) {
        return Err(SfeError::new(ErrorCode::Unsupported, "Trong file ZIP chỉ sao chép được, chưa cắt được."));
    }
    let paths: Vec<PathBuf> = sessions.real_paths(session, &ids)?.iter().map(|p| plain(p)).collect();
    clipboard::write(&paths, cut)
}

#[tauri::command(async)]
pub fn space_clipboard(spaces: State<'_, Arc<Spaces>>, session: u32, id: u32, cut: bool) -> Result<(), SfeError> {
    let (_, path) = spaces.target(session, id)?;
    clipboard::write(&[plain(&path)], cut)
}

#[tauri::command]
pub async fn file_rename(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    id: u32,
    name: String,
) -> Result<OpSummary, SfeError> {
    let path = sessions.shell_paths(session, &[id])?.remove(0);
    let source = sessions.get(session)?;
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), &window));
    blocking(move || {
        let dir = path.parent().map(plain);
        let summary = execute(&journal, vec![FileOp::Rename { path, name }], Verb::Rename, dir.as_deref(), run)?;
        refresh(&source, &[id]);
        Ok(summary)
    })
    .await
}

#[tauri::command]
pub async fn file_new(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    folder: bool,
) -> Result<OpSummary, SfeError> {
    let dir = folder_of(&sessions, session)?;
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), &window));
    blocking(move || {
        let op = if folder {
            FileOp::NewFolder { name: free_name(&dir, "Thư mục mới", ""), dir: dir.clone() }
        } else {
            FileOp::NewFile { name: free_name(&dir, "Tệp mới", ".txt"), dir: dir.clone() }
        };
        execute(&journal, vec![op], Verb::Create, Some(&dir), run)
    })
    .await
}

async fn paste_into(files: &Files, window: &WebviewWindow, dest: PathBuf) -> Result<OpSummary, SfeError> {
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), window));
    blocking(move || {
        let held = clipboard::read();
        let seen = clipboard::sequence();
        let (summary, clear) = paste(&journal, held, &dest, run)?;
        if clear {
            // Đã dời xong thì không dán lần hai được; lỗi ở đây không đáng báo.
            let _ = clipboard::clear_if(seen);
        }
        Ok(summary)
    })
    .await
}

#[tauri::command]
pub async fn file_paste(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
) -> Result<OpSummary, SfeError> {
    if let Some((archive, inner)) = zip_of(&sessions, session) {
        let Some((paths, _)) = clipboard::read() else { return Ok(OpSummary::only("")) };
        return add_to_zip(archive, inner, paths).await;
    }
    let dest = folder_of(&sessions, session)?;
    paste_into(&files, &window, dest).await
}

/// Dán vào một thư mục đang chọn (lệnh Paste của menu Windows).
#[tauri::command]
pub async fn file_paste_into(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    id: u32,
) -> Result<OpSummary, SfeError> {
    let dest = plain(&sessions.shell_paths(session, &[id])?.remove(0));
    if !dest.is_dir() {
        return Err(SfeError::new(ErrorCode::Invalid, "Đây không phải thư mục."));
    }
    paste_into(&files, &window, dest).await
}

#[tauri::command]
pub async fn file_undo(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
) -> Result<OpSummary, SfeError> {
    // Kết quả tìm kiếm không phải một thư mục: khi đó không chọn lại gì.
    let view = sessions.folder(session).ok().map(|folder| plain(folder.dir()));
    let (journal, undoing, run) = (files.journal.clone(), files.undoing.clone(), runner(files.exe.clone(), &window));
    blocking(move || undo_last(&journal, &undoing, view.as_deref(), run)).await
}

#[tauri::command]
pub async fn file_redo(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
) -> Result<OpSummary, SfeError> {
    // Kết quả tìm kiếm không phải một thư mục: khi đó không chọn lại gì.
    let view = sessions.folder(session).ok().map(|folder| plain(folder.dir()));
    let (journal, undoing, run) = (files.journal.clone(), files.undoing.clone(), runner(files.exe.clone(), &window));
    blocking(move || redo_last(&journal, &undoing, view.as_deref(), run)).await
}

#[tauri::command]
pub async fn file_destroy(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
) -> Result<OpSummary, SfeError> {
    let paths = sessions.shell_paths(session, &ids)?;
    let source = sessions.get(session)?;
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), &window));
    blocking(move || {
        let summary = execute(&journal, vec![FileOp::Destroy { paths }], Verb::Delete, None, run)?;
        refresh(&source, &ids);
        Ok(summary)
    })
    .await
}

/// Thả file vào một thư mục: `id` là thư mục trong bảng đang hiện, không thì `path`.
#[tauri::command]
pub async fn file_drop(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    paths: Vec<PathBuf>,
    path: Option<PathBuf>,
    session: Option<u32>,
    id: Option<u32>,
    effect: Option<DropEffect>,
) -> Result<OpSummary, SfeError> {
    // Đọc phím ngay lúc nhận, trước khi người dùng kịp nhả.
    let (ctrl, shift) = (held(0x11), held(0x10));
    if let (Some(session), None, None) = (session, id, &path)
        && let Some((archive, inner)) = zip_of(&sessions, session)
    {
        return add_to_zip(archive, inner, paths).await;
    }
    let dest = match (session, id, path) {
        (Some(session), Some(id), _) => sessions.shell_paths(session, &[id])?.remove(0),
        (_, _, Some(path)) => path,
        (Some(session), None, None) => folder_of(&sessions, session)?,
        _ => return Ok(OpSummary::only("")),
    };
    // Thả một thư mục lên chính nó hay vào bên trong nó thì không làm gì.
    if paths.iter().any(|p| plain(&dest).starts_with(plain(p))) {
        return Ok(OpSummary::only(""));
    }
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), &window));
    blocking(move || {
        // Đã chọn từ menu chuột phải thì không đoán theo phím và ổ đĩa nữa.
        let cut = match effect {
            Some(effect) => effect == DropEffect::Move,
            None => moves(&paths, &dest, ctrl, shift),
        };
        let dir = plain(&dest);
        refuse_ambiguous(std::slice::from_ref(&dir))?;
        if effect == Some(DropEffect::Link) {
            return link_into(&journal, &paths, &dir);
        }
        // Thả lại đúng chỗ cũ là kéo nhầm: im lặng.
        if cut && paths.iter().all(|p| p.parent().is_some_and(|parent| same_path(parent, &dir))) {
            return Ok(OpSummary::only(""));
        }
        Ok(paste(&journal, Some((paths, cut)), &dir, run)?.0)
    })
    .await
}

/// Đổi tên nhiều mục theo một tên; `first` là mục đang gõ tên.
#[tauri::command]
pub async fn file_rename_many(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
    first: u32,
    name: String,
) -> Result<OpSummary, SfeError> {
    let ids = sessions.folder(session)?.in_order(&ids);
    let paths = sessions.shell_paths(session, &ids)?;
    let edited = sessions.shell_paths(session, &[first])?.remove(0);
    let dir = folder_of(&sessions, session)?;
    // Gõ kèm đuôi của file đang sửa thì đuôi đó không thành một phần của tên chung.
    let base = edited
        .extension()
        .and_then(|ext| name.strip_suffix(&format!(".{}", ext.to_string_lossy())))
        .unwrap_or(&name)
        .to_string();
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), &window));
    blocking(move || execute(&journal, plan_rename_many(&paths, &base), Verb::Rename, Some(&dir), run)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameItem {
    id: u32,
    name: String,
    folder: bool,
    modified_ms: i64,
}

/// Các mục sắp đổi tên, theo thứ tự đang hiện.
#[tauri::command(async)]
pub fn rename_items(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<Vec<RenameItem>, SfeError> {
    let ids = sessions.folder(session)?.in_order(&ids);
    ids.into_iter()
        .map(|id| {
            let path = sessions.shell_paths(session, &[id])?.remove(0);
            let meta = std::fs::symlink_metadata(exact(&path)).map_err(|e| SfeError::from_io(&e))?;
            let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            Ok(RenameItem { id, name, folder: meta.is_dir(), modified_ms: modified.map_or(0, |d| d.as_millis() as i64) })
        })
        .collect()
}

/// Đổi mỗi mục thành tên ở cùng vị trí trong `names`, hoàn tác một lần là về hết.
#[tauri::command]
pub async fn file_rename_list(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
    names: Vec<String>,
) -> Result<OpSummary, SfeError> {
    let paths = ids.iter().map(|&id| Ok(sessions.shell_paths(session, &[id])?.remove(0))).collect::<Result<Vec<_>, SfeError>>()?;
    let dir = folder_of(&sessions, session)?;
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), &window));
    blocking(move || execute(&journal, plan_rename_list(&paths, &names)?, Verb::Rename, Some(&dir), run)).await
}

#[derive(Serialize)]
pub struct NewType {
    ext: &'static str,
    label: &'static str,
}

#[tauri::command(async)]
pub fn new_types() -> Vec<NewType> {
    new_templates().into_iter().map(|t| NewType { ext: t.ext, label: t.label }).collect()
}

#[tauri::command]
pub async fn file_new_from(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    ext: String,
) -> Result<OpSummary, SfeError> {
    let dir = folder_of(&sessions, session)?;
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), &window));
    blocking(move || {
        let template = new_templates()
            .into_iter()
            .find(|t| t.ext == ext)
            .ok_or_else(|| SfeError::new(ErrorCode::NotFound, "Máy không còn đăng ký loại file này."))?;
        let name = free_name(&dir, &format!("{} mới", template.label), &format!(".{}", template.ext));
        let op = match template.source {
            Some(from) => FileOp::Template { from, dir: dir.clone(), name },
            None => FileOp::NewFile { dir: dir.clone(), name },
        };
        execute(&journal, vec![op], Verb::Create, Some(&dir), run)
    })
    .await
}

/// Lối tắt mới bằng trình hướng dẫn của Windows: nó hỏi đích rồi ghi vào file rỗng này.
#[tauri::command(async)]
pub fn new_shortcut(sessions: State<'_, Sessions>, session: u32) -> Result<(), SfeError> {
    let dir = folder_of(&sessions, session)?;
    let path = dir.join(free_name(&dir, "Lối tắt mới", ".lnk"));
    std::fs::File::create_new(&path).map_err(|e| SfeError::from_io(&e))?;
    shortcut_wizard(&path).spawn().map_err(|e| SfeError::from_io(&e))?;
    Ok(())
}

fn shortcut_wizard(path: &Path) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new("rundll32.exe");
    // Không đóng nháy: rundll32 lấy cả phần còn lại làm đường dẫn, có nháy thì nó thoát ngay.
    command.raw_arg(format!("appwiz.cpl,NewLinkHere {}", path.display()));
    command
}

/// Dán vào một thư mục theo đường dẫn: ô của Bản đồ, hay thư mục đang tìm.
#[tauri::command]
pub async fn file_paste_at(window: WebviewWindow, files: State<'_, Files>, path: PathBuf) -> Result<OpSummary, SfeError> {
    let dest = plain(&path);
    refuse_ambiguous(std::slice::from_ref(&dest))?;
    paste_into(&files, &window, dest).await
}

#[tauri::command]
pub async fn space_rename(
    window: WebviewWindow,
    files: State<'_, Files>,
    spaces: State<'_, Arc<Spaces>>,
    session: u32,
    id: u32,
    name: String,
) -> Result<OpSummary, SfeError> {
    let spaces = spaces.inner().clone();
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), &window));
    blocking(move || {
        let (space, path) = spaces.target(session, id)?;
        let summary = execute(&journal, vec![FileOp::Rename { path, name }], Verb::Rename, None, run)?;
        space.refresh(id);
        Ok(summary)
    })
    .await
}

/// Các mục của thư mục đang mở đã được Cắt, để làm mờ.
#[tauri::command(async)]
pub fn cut_ids(sessions: State<'_, Sessions>, session: u32) -> Result<Vec<u32>, SfeError> {
    let listing = sessions.folder(session)?;
    let dir = plain(listing.dir());
    let names: Vec<String> = clipboard::read()
        .filter(|(_, cut)| *cut)
        .map(|(paths, _)| paths)
        .unwrap_or_default()
        .iter()
        .filter(|p| p.parent().is_some_and(|parent| same_path(parent, &dir)))
        .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
        .collect();
    Ok(if names.is_empty() { Vec::new() } else { listing.ids_of(&names) })
}

/// Ghi các mục mới do app tự tạo (không qua Windows) để còn hoàn tác được.
fn created(journal: &Mutex<Journal>, paths: &[PathBuf], message: String) -> OpSummary {
    let done: Vec<Done> = paths
        .iter()
        .filter_map(|path| Some(Done::Created { stamp: stamp(path).ok()?, path: path.clone() }))
        .collect();
    let names = paths.iter().filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned())).collect();
    let undoable = !done.is_empty();
    lock(journal).record(Vec::new(), done);
    OpSummary { message, names, undoable }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupItem {
    name: String,
    /// Thư mục con sẽ chuyển vào; `None` là đưa vào Thùng rác.
    folder: Option<String>,
    reason: String,
    size: u64,
}

fn suggestions(dir: &Path) -> Result<Vec<CleanupItem>, SfeError> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let found = cleanup::suggest(dir, now).map_err(|e| SfeError::from_io(&e))?;
    Ok(found
        .into_iter()
        .map(|s| CleanupItem {
            name: s.path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            folder: match s.action {
                cleanup::Action::MoveTo(folder) => Some(folder),
                cleanup::Action::Delete => None,
            },
            reason: s.reason,
            size: s.size,
        })
        .collect())
}

/// Làm đúng những đề xuất người dùng đã chọn. Đề xuất được tính lại, nên không thể bị xúi làm việc
/// ngoài danh sách; xóa đi qua Thùng rác, và cả đợt hoàn tác bằng một lần Ctrl Z.
fn clean(journal: &Mutex<Journal>, dir: &Path, names: &[String], run: impl FnOnce(&OpRequest) -> Result<Report, SfeError>) -> Result<OpSummary, SfeError> {
    let (mut moves, mut deletes) = (Vec::new(), Vec::new());
    for item in suggestions(dir)?.into_iter().filter(|i| names.contains(&i.name)) {
        let from = dir.join(&item.name);
        match item.folder {
            Some(folder) => {
                let to_dir = dir.join(folder);
                std::fs::create_dir_all(exact(&to_dir)).map_err(|e| SfeError::from_io(&e))?;
                moves.push(MoveItem { from, to_dir, name: None });
            }
            None => deletes.push(from),
        }
    }
    let count = moves.len() + deletes.len();
    if count == 0 {
        return Ok(OpSummary::only("Không còn gì để dọn"));
    }
    let mut ops = Vec::new();
    if !moves.is_empty() {
        ops.push(FileOp::Move { items: moves });
    }
    if !deletes.is_empty() {
        ops.push(FileOp::Delete { paths: deletes });
    }
    let mut left = 0;
    let mut summary = execute(journal, ops.clone(), Verb::Move, None, |request| {
        let report = run(request)?;
        left = missing(&ops, &report.done);
        Ok(report)
    })?;
    summary.message = sentence(&[(left, format!("{left} mục chưa dọn được"))], format!("Đã dọn {} mục", count - left as usize));
    Ok(summary)
}

#[tauri::command]
pub async fn cleanup_suggest(sessions: State<'_, Sessions>, session: u32) -> Result<Vec<CleanupItem>, SfeError> {
    let dir = folder_of(&sessions, session)?;
    blocking(move || suggestions(&dir)).await
}

#[tauri::command]
pub async fn cleanup_apply(window: WebviewWindow, files: State<'_, Files>, sessions: State<'_, Sessions>, session: u32, names: Vec<String>) -> Result<OpSummary, SfeError> {
    let dir = folder_of(&sessions, session)?;
    let journal = files.journal.clone();
    let run = runner(files.exe.clone(), &window);
    blocking(move || clean(&journal, &dir, &names, run)).await
}

/// Đưa các bản trùng đã chọn vào Thùng rác.
#[tauri::command]
pub async fn delete_duplicates(window: WebviewWindow, files: State<'_, Files>, duplicates: State<'_, Duplicates>, chosen: Vec<(usize, usize)>) -> Result<OpSummary, SfeError> {
    let paths = chosen_copies(&lock(&duplicates.0), &chosen);
    if paths.is_empty() {
        return Ok(OpSummary::only("Không có gì để xóa"));
    }
    let journal = files.journal.clone();
    let run = runner(files.exe.clone(), &window);
    blocking(move || execute(&journal, vec![FileOp::Delete { paths }], Verb::Delete, None, run)).await
}

/// Chép các mục khác nhau từ `from` sang `to`, giữ đường dẫn tương đối. Trùng tên thì Windows hỏi.
fn sync_ops(from: &Path, to: &Path, rels: &[String]) -> Result<Vec<FileOp>, SfeError> {
    let mut by_dir = std::collections::BTreeMap::<PathBuf, Vec<PathBuf>>::new();
    for rel in rels {
        let rel = Path::new(rel);
        if rel.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
            return Err(SfeError::new(ErrorCode::Invalid, "Đường dẫn không hợp lệ."));
        }
        let dir = to.join(rel).parent().unwrap_or(to).to_path_buf();
        by_dir.entry(dir).or_default().push(from.join(rel));
    }
    Ok(by_dir.into_iter().map(|(dest, paths)| FileOp::Copy { paths, dest, keep_both: false }).collect())
}

#[tauri::command]
pub async fn sync_folders(window: WebviewWindow, files: State<'_, Files>, sessions: State<'_, Sessions>, from: String, to: String, rels: Vec<String>) -> Result<OpSummary, SfeError> {
    let (from, to) = (sessions.resolve(&from), sessions.resolve(&to));
    let ops = sync_ops(&from, &to, &rels)?;
    if ops.is_empty() {
        return Ok(OpSummary::only("Không có gì để chép"));
    }
    let journal = files.journal.clone();
    let run = runner(files.exe.clone(), &window);
    blocking(move || execute(&journal, ops, Verb::Copy, None, run)).await
}

/// Ghi những mục hàng đợi đã chép, để Ctrl Z bỏ được.
pub(crate) fn record_copies(journal: &Mutex<Journal>, created: &[PathBuf]) {
    let done: Vec<Done> = created
        .iter()
        .filter_map(|to| Some(Done::Copied { stamp: stamp(to).ok()?, to: to.clone(), replaced: false }))
        .collect();
    if !done.is_empty() {
        lock(journal).record(Vec::new(), done);
    }
}

/// Nén các mục đang chọn thành một file ZIP cạnh chúng.
#[tauri::command]
pub async fn zip_compress(files: State<'_, Files>, sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<OpSummary, SfeError> {
    let dir = folder_of(&sessions, session)?;
    let paths = sessions.shell_paths(session, &sessions.folder(session)?.in_order(&ids))?;
    let journal = files.journal.clone();
    blocking(move || {
        let Some(first) = paths.first() else { return Ok(OpSummary::only("Chưa chọn gì để nén")) };
        let stem = if first.is_dir() { first.file_name() } else { first.file_stem() };
        let out = dir.join(free_name(&dir, &stem.unwrap_or_default().to_string_lossy(), ".zip"));
        compress_with(&paths, &out, &crate::zips::Running::start().0)?;
        Ok(created(&journal, &[out], format!("Đã nén {} mục", paths.len())))
    })
    .await
}

/// Một thư mục mới mang tên file ZIP, nằm cạnh nó.
fn beside(archive: &Path) -> Result<PathBuf, SfeError> {
    let dir = archive.parent().ok_or_else(|| SfeError::new(ErrorCode::Invalid, "Không có thư mục chứa."))?;
    let out = dir.join(free_name(dir, &archive.file_stem().unwrap_or_default().to_string_lossy(), ""));
    std::fs::create_dir(&out).map_err(|e| SfeError::from_io(&e))?;
    Ok(out)
}

/// Giải nén một file nén vào thư mục mới `out`. ZIP dùng kiểu nén lạ thì nhờ `tar.exe` của Windows.
fn unpack(archive: &Path, inner: &str, only: &[String], out: &Path, job: &Job) -> Result<(), SfeError> {
    if is_other_archive(archive) {
        return extract_other(archive, out, job);
    }
    match extract_with(archive, inner, only, out, crate::zips::password().as_deref(), job) {
        Err(e) if e.code == ErrorCode::Unsupported && inner.is_empty() && only.is_empty() => {
            let _ = std::fs::remove_dir_all(out);
            std::fs::create_dir(out).map_err(|e| SfeError::from_io(&e))?;
            extract_other(archive, out, job).map_err(|_| e)
        }
        done => done.map(drop),
    }
}

/// Giải nén: các file nén đang chọn, hoặc (đang ở trong ZIP) các mục đang chọn; `ids` rỗng là tất cả.
#[tauri::command]
pub async fn zip_extract(files: State<'_, Files>, sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>) -> Result<OpSummary, SfeError> {
    let listing = sessions.folder(session)?;
    let journal = files.journal.clone();
    let jobs: Vec<(PathBuf, String, Vec<String>)> = match listing.archive() {
        Some((archive, inner)) => vec![(archive.clone(), inner.clone(), listing.names_of(&ids))],
        None => sessions.shell_paths(session, &ids)?.into_iter().map(|p| (p, String::new(), Vec::new())).collect(),
    };
    let inside = listing.archive().is_some();
    blocking(move || {
        let running = crate::zips::Running::start();
        let mut made = Vec::new();
        for (archive, inner, only) in jobs {
            let out = beside(&archive)?;
            if let Err(e) = unpack(&archive, &inner, &only, &out, &running.0) {
                // Hủy hay sai mật khẩu thì dọn thư mục vừa tạo; lỗi khác giữ phần đã ra để Ctrl Z dọn được.
                if matches!(e.code, ErrorCode::Password | ErrorCode::Cancelled) {
                    let _ = std::fs::remove_dir_all(&out);
                } else {
                    made.push(out);
                }
                created(&journal, &made, String::new());
                return Err(e);
            }
            made.push(out);
        }
        let message = match made.first() {
            Some(first) if inside => format!("Đã giải nén vào {}", first.display()),
            _ => format!("Đã giải nén {} file nén", made.len()),
        };
        let mut summary = created(&journal, &made, message);
        if inside {
            summary.names.clear();
        }
        Ok(summary)
    })
    .await
}

/// Thêm file, thư mục vào thư mục đang mở bên trong một file ZIP.
async fn add_to_zip(archive: PathBuf, inner: String, paths: Vec<PathBuf>) -> Result<OpSummary, SfeError> {
    // Kéo nhầm trong cùng file ZIP chỉ tạo ra bản trùng.
    if paths.iter().all(|p| crate::commands::is_staged(p)) {
        return Ok(OpSummary::only(""));
    }
    blocking(move || {
        let running = crate::zips::Running::start();
        add(&archive, &inner, &paths, &running.0)?;
        Ok(OpSummary::only(&format!("Đã thêm {} mục vào file ZIP", paths.len())))
    })
    .await
}

/// File ZIP và thư mục bên trong mà phiên này đang xem.
fn zip_of(sessions: &Sessions, session: u32) -> Option<(PathBuf, String)> {
    sessions.folder(session).ok()?.archive().cloned()
}

#[tauri::command(async)]
pub fn bin_list() -> Vec<Trashed> {
    recycle::list()
}

/// Đưa các mục về chỗ cũ; chỗ cũ đã có tên đó thì đặt tên khác.
fn restore_ops(items: &[Trashed], ids: &[String]) -> Result<Vec<MoveItem>, SfeError> {
    let mut taken = Vec::new();
    items
        .iter()
        .filter(|item| ids.contains(&item.id))
        .map(|item| {
            let to_dir = PathBuf::from(&item.from);
            std::fs::create_dir_all(exact(&to_dir)).map_err(|e| SfeError::from_io(&e))?;
            let name = Path::new(&item.name);
            let (base, ext) = match name.extension().filter(|_| !item.folder) {
                Some(ext) => (name.file_stem().unwrap_or_default(), format!(".{}", ext.to_string_lossy())),
                None => (name.as_os_str(), String::new()),
            };
            let base = base.to_string_lossy();
            // Hai mục cùng tên về cùng chỗ trong một lần cũng không được đè nhau.
            let mut free = free_name(&to_dir, &base, &ext);
            let mut n = 1;
            while taken.contains(&to_dir.join(&free).to_string_lossy().to_lowercase()) {
                n += 1;
                free = free_name(&to_dir, &format!("{base} - {n}"), &ext);
            }
            taken.push(to_dir.join(&free).to_string_lossy().to_lowercase());
            Ok(MoveItem { from: PathBuf::from(&item.id), to_dir, name: Some(free) })
        })
        .collect()
}

#[tauri::command]
pub async fn bin_restore(window: WebviewWindow, files: State<'_, Files>, ids: Vec<String>) -> Result<OpSummary, SfeError> {
    let run = runner(files.exe.clone(), &window);
    blocking(move || {
        let items = restore_ops(&recycle::list(), &ids)?;
        if items.is_empty() {
            return Ok(OpSummary::only("Không còn gì để khôi phục"));
        }
        let count = items.len();
        let report = run(&OpRequest { ops: vec![FileOp::Move { items }], owner: 0, recycle_only: true, silent: false })?;
        let restored = report.done.iter().filter(|d| matches!(d, Done::Moved { .. })).count();
        Ok(match report.error {
            Some(error) => OpSummary::only(&format!("Khôi phục gặp lỗi: {}", error.message)),
            None => OpSummary::only(&format!("Đã khôi phục {restored}/{count} mục")),
        })
    })
    .await
}

/// Dọn sạch Thùng rác. Giao diện đã hỏi người dùng.
#[tauri::command]
pub async fn bin_empty() -> Result<(), SfeError> {
    blocking(sfe_shell::empty_recycle_bin).await
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetAsyncKeyState(key: i32) -> i16;
}

/// Nút chuột phải có đang được giữ không.
#[tauri::command]
pub fn right_held() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetSystemMetrics(index: i32) -> i32;
    }
    // Đổi nút chuột (SM_SWAPBUTTON) thì nút "phải" là nút vật lý bên trái.
    let swapped = unsafe { GetSystemMetrics(23) } != 0;
    held(if swapped { 0x01 } else { 0x02 })
}

fn held(key: i32) -> bool {
    unsafe { GetAsyncKeyState(key) < 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sfe_core::fileop::Stamp;

    const STAMP: Stamp = Stamp { dir: false, size: 0, modified: 0, digest: 0 };

    #[test]
    fn right_drop_makes_shortcuts_that_point_at_the_items() {
        let d = tempfile::tempdir().unwrap();
        let target = d.path().join("kho");
        let into = d.path().join("vao");
        std::fs::create_dir(&target).unwrap();
        std::fs::create_dir(&into).unwrap();
        let journal = Mutex::new(Journal::default());
        let summary = link_into(&journal, std::slice::from_ref(&target), &into).unwrap();
        assert_eq!(summary.names, ["kho - Lối tắt.lnk"]);
        assert!(into.join("kho - Lối tắt.lnk").metadata().unwrap().len() > 0);
    }

    #[test]
    #[ignore = "mở trình hướng dẫn thật trên màn hình: cargo test -- --ignored shortcut_wizard"]
    fn shortcut_wizard_stays_open() {
        let d = tempfile::tempdir().unwrap();
        let link = d.path().join("Lối tắt mới.lnk");
        std::fs::File::create_new(&link).unwrap();
        let mut wizard = shortcut_wizard(&link).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(3));
        let exited = wizard.try_wait().unwrap();
        let _ = wizard.kill();
        assert!(exited.is_none(), "rundll32 thoát ngay: {exited:?}");
    }

    fn copied(to: &str, replaced: bool) -> Done {
        Done::Copied { to: to.into(), stamp: STAMP, replaced }
    }

    fn report(done: Vec<Done>) -> Report {
        Report { done, ..Report::default() }
    }

    fn delete() -> Vec<FileOp> {
        vec![FileOp::Delete { paths: vec!["C:\\x\\a".into()] }]
    }

    #[test]
    fn drop_moves_within_a_volume_and_copies_across() {
        let from = vec![PathBuf::from(r"C:\a\x.txt")];
        assert!(moves(&from, Path::new(r"c:\b"), false, false));
        assert!(!moves(&from, Path::new(r"D:\b"), false, false));
        assert!(moves(&from, Path::new(r"D:\b"), false, true));
        assert!(!moves(&from, Path::new(r"C:\b"), true, false));
    }

    #[test]
    fn partial_report_is_journaled_and_says_why() {
        let journal = Mutex::<Journal>::default();
        let partial = Report {
            done: vec![copied("C:\\d\\a", false)],
            error: Some(SfeError::new(ErrorCode::Io, "Ổ đã đầy.")),
            aborted: false,
        };
        let summary = execute(&journal, delete(), Verb::Copy, None, |_| Ok(partial.clone())).unwrap();
        assert_eq!(summary.message, "Đã chép 1 mục · Ổ đã đầy.");
        assert!(summary.undoable);
        assert!(lock(&journal).pop().is_some());
    }

    #[test]
    fn summary_counts_top_level_items_and_names_those_in_destination() {
        let journal = Mutex::<Journal>::default();
        let done = vec![copied("C:\\d\\kho\\a", false), copied("C:\\d\\kho", false), copied("C:\\d\\b", true)];
        let summary =
            execute(&journal, delete(), Verb::Copy, Some(Path::new("C:\\d")), |_| Ok(report(done.clone()))).unwrap();
        assert_eq!(summary.message, "Đã chép 2 mục · 1 mục đã ghi đè không khôi phục được");
        assert_eq!(summary.names, ["kho", "b"]);
    }

    #[test]
    fn permanent_delete_is_said_and_not_undoable() {
        let journal = Mutex::<Journal>::default();
        let done = vec![Done::Deleted { from: "Z:\\a".into(), bin: None }];
        let summary = execute(&journal, delete(), Verb::Delete, None, |_| Ok(report(done.clone()))).unwrap();
        assert_eq!(summary.message, "Đã xóa vĩnh viễn 1 mục, không hoàn tác được");
        assert!(!summary.undoable);
    }

    #[test]
    fn cancelled_with_nothing_done() {
        let journal = Mutex::<Journal>::default();
        let summary = execute(&journal, delete(), Verb::Delete, None, |_| {
            Ok(Report { aborted: true, ..Report::default() })
        })
        .unwrap();
        assert_eq!(summary.message, "Đã hủy");
        assert!(!summary.undoable);
    }

    #[test]
    fn undo_runs_recycle_only_once_per_entry() {
        let journal = Mutex::<Journal>::default();
        let gate = Mutex::default();
        lock(&journal).push(vec![deleted("C:\\x\\a")]);
        let mut seen = Vec::new();
        let first = undo_last(&journal, &gate, None, |request| {
            seen.push(request.recycle_only);
            Ok(all_done(request))
        })
        .unwrap();
        assert_eq!(first.message, "Đã hoàn tác");
        assert_eq!(seen, [true]);
        let second = undo_last(&journal, &gate, None, |_| panic!("không còn gì để chạy")).unwrap();
        assert_eq!(second.message, "Không còn gì để hoàn tác");
    }

    /// Một mục đã xóa mà "Thùng rác" là một file có thật.
    fn deleted(from: &str) -> Done {
        Done::Deleted { from: from.into(), bin: Some(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml").into()) }
    }

    /// Kết quả như khi Windows làm xong mọi mục được yêu cầu.
    fn all_done(request: &OpRequest) -> Report {
        let items = request.ops.iter().flat_map(|op| match op {
            FileOp::Move { items } => items.clone(),
            _ => Vec::new(),
        });
        report(
            items
                .map(|i| Done::Moved {
                    to: i.to_dir.join(i.name.unwrap_or_default()),
                    from: i.from,
                    stamp: STAMP,
                    replaced: false,
                })
                .collect(),
        )
    }

    #[test]
    fn undo_says_how_many_items_windows_did_not_do() {
        let (journal, gate) = (Mutex::<Journal>::default(), Mutex::default());
        lock(&journal).push(vec![deleted("C:\\x\\a"), deleted("C:\\x\\b")]);
        let summary = undo_last(&journal, &gate, None, |_| Ok(Report::default())).unwrap();
        assert_eq!(summary.message, "2 mục chưa hoàn tác được");
    }

    #[test]
    fn undo_only_names_items_of_the_folder_on_screen() {
        let (journal, gate) = (Mutex::<Journal>::default(), Mutex::default());
        lock(&journal).push(vec![deleted("C:\\x\\a"), deleted("C:\\y\\b")]);
        let summary = undo_last(&journal, &gate, Some(Path::new("C:\\X")), |r| Ok(all_done(r))).unwrap();
        assert_eq!(summary.names, ["a"]);
    }

    /// Lần thứ hai phải đợi lần thứ nhất xong rồi mới xét mục của mình.
    #[test]
    fn two_undos_run_one_after_the_other() {
        let (journal, gate) = (Arc::new(Mutex::<Journal>::default()), Arc::new(Mutex::default()));
        lock(&journal).push(vec![deleted("C:\\x\\a")]);
        lock(&journal).push(vec![deleted("C:\\x\\b")]);
        let running = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let threads: Vec<_> = (0..2)
            .map(|_| {
                let (journal, gate, running) = (journal.clone(), gate.clone(), running.clone());
                std::thread::spawn(move || {
                    undo_last(&journal, &gate, None, |request| {
                        use std::sync::atomic::Ordering::SeqCst;
                        assert_eq!(running.fetch_add(1, SeqCst), 0, "hai lần hoàn tác chạy chồng nhau");
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        running.fetch_sub(1, SeqCst);
                        Ok(all_done(request))
                    })
                    .unwrap()
                })
            })
            .collect();
        threads.into_iter().for_each(|t| assert_eq!(t.join().unwrap().message, "Đã hoàn tác"));
    }

    /// Windows báo đường dẫn đầy đủ, còn thư mục đang mở có thể mang tên ngắn (`RUNNER~1`).
    #[test]
    fn a_folder_opened_by_its_short_name_still_selects_new_items() {
        let d = tempfile::tempdir().unwrap();
        let long = plain(&std::fs::canonicalize(d.path()).unwrap()).join("thư mục có tên dài");
        std::fs::create_dir(&long).unwrap();
        let quoted = format!("for %I in (\"{}\") do @echo %~snxI", long.display());
        let out = std::os::windows::process::CommandExt::raw_arg(std::process::Command::new("cmd").arg("/c"), quoted)
            .output()
            .unwrap();
        let name = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !name.is_ascii() || !name.contains('~') {
            return; // Ổ này không tạo tên ngắn.
        }
        let short = long.with_file_name(name);
        let done = report(vec![copied(long.join("moi.txt").to_str().unwrap(), false)]);
        assert_eq!(summarize(&done, Verb::Copy, Some(&short)).names, ["moi.txt"]);
    }

    #[test]
    fn a_folder_windows_would_misread_takes_no_new_items() {
        let d = tempfile::tempdir().unwrap();
        let exact = PathBuf::from(format!(r"\\?\{}\foo.", d.path().display()));
        std::fs::create_dir(&exact).unwrap();
        let sessions = Sessions::default();
        let id = sessions.open_folder(0, &d.path().join("foo."), Default::default(), |_| {});
        let refused = folder_of(&sessions, id).is_err();
        sessions.folder(id).unwrap().cancel();
        let _ = std::fs::remove_dir(&exact);
        assert!(refused);
    }

    #[test]
    fn paste_with_nothing_on_the_clipboard_does_nothing() {
        let journal = Mutex::<Journal>::default();
        for held in [None, Some((Vec::new(), false))] {
            let (summary, clear) =
                paste(&journal, held, Path::new("C:\\d"), |_| panic!("không được chạy")).unwrap();
            assert_eq!(summary.message, "Không có gì để dán");
            assert!(!clear);
        }
    }

    #[test]
    fn cut_clears_the_clipboard_only_when_it_fully_succeeds() {
        let journal = Mutex::<Journal>::default();
        let held = || Some((vec![PathBuf::from("C:\\khac\\a")], true));
        let ok = report(vec![Done::Moved { from: "C:\\khac\\a".into(), to: "C:\\d\\a".into(), stamp: STAMP, replaced: false }]);
        assert!(paste(&journal, held(), Path::new("C:\\d"), |_| Ok(ok.clone())).unwrap().1);
        let stopped = Report { aborted: true, ..ok.clone() };
        assert!(!paste(&journal, held(), Path::new("C:\\d"), |_| Ok(stopped.clone())).unwrap().1);
        let (same, clear) = paste(&journal, held(), Path::new("C:\\khac"), |_| panic!("không được chạy")).unwrap();
        assert_eq!(same.message, "Các mục đã ở sẵn trong thư mục này");
        assert!(!clear);
    }

    #[test]
    fn stale_or_filtered_ids_never_reach_a_command() {
        let sessions = Sessions::default();
        let err = sessions.shell_paths(7, &[0]).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
    }
}
