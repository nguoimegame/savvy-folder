//! Run file operations, log history, undo, and redo. Tauri-agnostic: `run` invokes the helper
//! process so tests can substitute it.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use sfe_core::error::SfeError;
use sfe_core::fileop::{Done, FileOp, Journal, Report, Undo, plan_paste, plan_undo, stamp};
use sfe_core::path::{long, same_place};
use sfe_core::sync::lock;
use sfe_shell::OpRequest;

use crate::sessions::refuse_ambiguous;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpSummary {
    pub message: String,
    /// Names of newly created items in the destination folder, so the UI can select them.
    pub names: Vec<String>,
    pub undoable: bool,
}

impl OpSummary {
    pub(super) fn only(message: &str) -> Self {
        Self { message: message.into(), names: Vec::new(), undoable: false }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Verb {
    Delete,
    Copy,
    Move,
    Rename,
    Create,
    Redo,
}

/// Status message, with parts joined by "·".
pub(super) fn sentence(parts: &[(u32, String)], first: String) -> String {
    let rest = parts.iter().filter(|(n, _)| *n > 0).map(|(_, text)| text.clone());
    std::iter::once(first).chain(rest).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
}

fn summarize(report: &Report, verb: Verb, dest: Option<&Path>) -> OpSummary {
    // Do not count an item separately if its parent folder was also processed in the same batch.
    let top: Vec<&Done> = report
        .done
        .iter()
        .filter(|d| {
            let path = d.result();
            !report.done.iter().any(|o| path != o.result() && path.starts_with(o.result()))
        })
        .collect();
    let permanent = top.iter().filter(|d| matches!(d, Done::Deleted { bin: None, .. })).count();
    let replaced = report
        .done
        .iter()
        .filter(|d| d.replaced())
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
            .map(|d| d.result())
            .filter(|p| p.parent().is_some_and(|dir| same_path(dir, dest)))
            .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
            .collect()
    });
    OpSummary { message, names, undoable: top.len() > permanent }
}

/// Incomplete delete, rename, or move: which programs are locking the remaining files.
fn held_by(ops: &[FileOp], done: &[Done]) -> Vec<String> {
    let left: Vec<PathBuf> = ops
        .iter()
        .flat_map(FileOp::leaving)
        .filter(|item| !done.iter().filter_map(Done::left).any(|from| same_path(from, item)))
        .map(Path::to_path_buf)
        .collect();
    sfe_shell::holders(&left)
}

/// Run an operation and log what succeeded. Do not hold the history lock while it runs.
pub(super) fn execute(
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
    // Permanent deletion cannot be undone: keep Ctrl+Z pointing at the previous operation.
    if !matches!(request.ops.first(), Some(FileOp::Destroy { .. })) {
        lock(journal).record(request.ops, report.done);
    }
    Ok(summary)
}

/// Same location, even if one side uses an 8.3 short name like `RUNNER~1`.
pub(super) fn same_path(a: &Path, b: &Path) -> bool {
    // Items no longer on disk cannot be expanded: compare as written.
    let full = |p: &Path| long(p).unwrap_or_else(|| p.to_path_buf());
    same_place(&full(a), &full(b))
}

/// Requested items Windows did not report as done: skipped in a dialog, blocked, or missing.
pub(super) fn missing(ops: &[FileOp], done: &[Done]) -> u32 {
    let asked: Vec<&Path> = ops.iter().flat_map(FileOp::leaving).collect();
    let did: Vec<&Path> = done.iter().map(|d| d.left().unwrap_or(d.result())).collect();
    // Each completed operation accounts for at most one requested item.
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

/// Undo the most recent operation. Undo itself is not logged. `view` is the current folder; only
/// names of items inside it are returned for the UI to select.
pub(super) fn undo_last(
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
            .map(Done::result)
            .filter(|p| p.parent().zip(view).is_some_and(|(dir, view)| same_path(dir, view)))
            .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
            .collect();
    }
    // Only allow redo after a complete undo; redoing a partial undo could target wrong paths.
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

/// Redo the most recently undone operation.
pub(super) fn redo_last(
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

/// Copy temporarily extracted files to `dest` without overwriting or logging: undo would delete
/// the only remaining copy after items leave the ZIP. Also returns whether all items arrived.
pub(super) fn paste_out(
    paths: Vec<PathBuf>,
    dest: &Path,
    run: impl FnOnce(&OpRequest) -> Result<Report, SfeError>,
) -> Result<(OpSummary, bool), SfeError> {
    let count = paths.len();
    let ops = vec![FileOp::Copy { paths, dest: dest.to_path_buf(), keep_both: true }];
    let request = OpRequest { ops, owner: 0, recycle_only: false, silent: false };
    let report = run(&request)?;
    let mut summary = summarize(&report, Verb::Move, Some(dest));
    summary.undoable = false;
    let arrived = summary.names.len() == count && report.error.is_none() && !report.aborted;
    Ok((summary, arrived))
}

/// Paste clipboard contents into `dest`. Also returns whether the clipboard should be cleared.
pub(super) fn paste(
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

/// Record new items created directly by the app (not via Windows) so they can be undone.
pub(super) fn created(journal: &Mutex<Journal>, paths: &[PathBuf], message: String) -> OpSummary {
    let done: Vec<Done> = paths
        .iter()
        .filter_map(|path| Some(Done::Created { stamp: stamp(path).ok()?, path: path.clone() }))
        .collect();
    let names = paths.iter().filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned())).collect();
    let undoable = !done.is_empty();
    lock(journal).record(Vec::new(), done);
    OpSummary { message, names, undoable }
}

/// Record items copied by the queue so Ctrl+Z can remove them.
pub(crate) fn record_copies(journal: &Mutex<Journal>, created: &[PathBuf]) {
    let done: Vec<Done> = created
        .iter()
        .filter_map(|to| Some(Done::Copied { stamp: stamp(to).ok()?, to: to.clone(), replaced: false }))
        .collect();
    if !done.is_empty() {
        lock(journal).record(Vec::new(), done);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use sfe_core::error::ErrorCode;
    use sfe_core::fileop::Stamp;
    use sfe_core::path::plain;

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

    /// A deleted item whose "Recycle Bin" is a real file.
    fn deleted(from: &str) -> Done {
        Done::Deleted { from: from.into(), bin: Some(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml").into()) }
    }

    /// Result representing Windows completing every requested item.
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

    /// The second call must wait for the first to finish before inspecting its own items.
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

    /// Windows reports full paths, while the open folder may use a short name (`RUNNER~1`).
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
            return; // This drive does not generate short names.
        }
        let short = long.with_file_name(name);
        let done = report(vec![copied(long.join("moi.txt").to_str().unwrap(), false)]);
        assert_eq!(summarize(&done, Verb::Copy, Some(&short)).names, ["moi.txt"]);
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
}
