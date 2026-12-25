//! Lệnh thao tác file: đổi `id` ra đường dẫn, chạy trong tiến trình phụ, ghi nhật ký để hoàn tác.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sfe_core::clipboard;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::{Done, FileOp, Journal, Report, Undo, free_name, plan_paste, plan_undo};
use sfe_core::path::plain;
use sfe_shell::{OpRequest, run_op};
use tauri::{State, WebviewWindow};

use crate::commands::{Sessions, Source, blocking, lock, refuse_ambiguous};
use crate::space::Spaces;

/// Nhật ký dùng chung và chỗ của tiến trình phụ.
pub struct Files {
    exe: PathBuf,
    journal: Arc<Mutex<Journal>>,
}

impl Files {
    pub fn new(exe: PathBuf) -> Self {
        Self { exe, journal: Arc::default() }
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
            .filter(|p| p.parent() == Some(dest))
            .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
            .collect()
    });
    OpSummary { message, names, undoable: top.len() > permanent }
}

/// Chạy một lệnh và ghi nhật ký những gì đã xong. Không giữ khóa nhật ký trong lúc chạy.
fn execute(
    journal: &Mutex<Journal>,
    ops: Vec<FileOp>,
    verb: Verb,
    dest: Option<&Path>,
    run: impl FnOnce(&OpRequest) -> Result<Report, SfeError>,
) -> Result<OpSummary, SfeError> {
    let report = run(&OpRequest { ops, owner: 0, recycle_only: false, silent: false })?;
    let summary = summarize(&report, verb, dest);
    lock(journal).push(report.done);
    Ok(summary)
}

/// Hoàn tác lệnh mới nhất. Bản thân việc hoàn tác không vào nhật ký.
fn undo_last(
    journal: &Mutex<Journal>,
    run: impl FnOnce(&OpRequest) -> Result<Report, SfeError>,
) -> Result<OpSummary, SfeError> {
    let Some(done) = lock(journal).pop() else {
        return Ok(OpSummary::only("Không còn gì để hoàn tác"));
    };
    let Undo { ops, skipped, overwritten, permanent } = plan_undo(&done);
    let (mut first, mut names) = (String::new(), Vec::new());
    if !ops.is_empty() {
        let report = run(&OpRequest { ops, owner: 0, recycle_only: true, silent: false })?;
        first = match &report.error {
            Some(error) => format!("Hoàn tác gặp lỗi: {}", error.message),
            None if report.aborted => "Đã dừng hoàn tác".into(),
            None => "Đã hoàn tác".into(),
        };
        names = report
            .done
            .iter()
            .filter(|d| !matches!(d, Done::Deleted { .. }))
            .filter_map(|d| Some(result_of(d).file_name()?.to_string_lossy().into_owned()))
            .collect();
    }
    let message = sentence(
        &[
            (skipped, format!("Bỏ qua {skipped} mục đã thay đổi")),
            (overwritten, format!("{overwritten} mục đã ghi đè không khôi phục được")),
            (permanent, format!("{permanent} mục đã xóa vĩnh viễn")),
        ],
        first,
    );
    Ok(OpSummary { message, names, undoable: false })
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
    Ok(plain(sessions.folder(session)?.dir()))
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
    let paths: Vec<PathBuf> = sessions.shell_paths(session, &ids)?.iter().map(|p| plain(p)).collect();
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
        let (summary, clear) = paste(&journal, clipboard::read(), &dest, run)?;
        if clear {
            // Đã dời xong thì không dán lần hai được; lỗi ở đây không đáng báo.
            let _ = clipboard::clear();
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
pub async fn file_undo(window: WebviewWindow, files: State<'_, Files>) -> Result<OpSummary, SfeError> {
    let (journal, run) = (files.journal.clone(), runner(files.exe.clone(), &window));
    blocking(move || undo_last(&journal, run)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use sfe_core::fileop::Stamp;

    const STAMP: Stamp = Stamp { dir: false, size: 0, modified: 0, digest: 0 };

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
        lock(&journal).push(vec![Done::Deleted { from: "C:\\x\\a".into(), bin: Some(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml").into()) }]);
        let mut seen = Vec::new();
        let first = undo_last(&journal, |request| {
            seen.push(request.recycle_only);
            Ok(Report::default())
        })
        .unwrap();
        assert_eq!(first.message, "Đã hoàn tác");
        assert_eq!(seen, [true]);
        let second = undo_last(&journal, |_| panic!("không còn gì để chạy")).unwrap();
        assert_eq!(second.message, "Không còn gì để hoàn tác");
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
