//! Search session against real folders.
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use sfe_core::error::ErrorCode;
use sfe_core::listing::{Kind, Row, SortKey};
use sfe_core::search::{Phase, Search, SearchEvent, SearchView};
use sfe_core::space::Space;
use tempfile::{TempDir, tempdir};

const WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
struct Status {
    version: u64,
    total: u32,
    hidden: u32,
    read: u64,
    unreadable: u32,
    phase: Phase,
    finished_ms: Option<i64>,
}

struct Opened {
    search: Arc<Search>,
    rx: Receiver<SearchEvent>,
}

impl Drop for Opened {
    fn drop(&mut self) {
        self.search.close();
        self.search.space().suspend();
    }
}

fn view(query: &str) -> SearchView {
    SearchView { query: query.into(), ..SearchView::default() }
}

fn search_in(space: Arc<Space>, scope: &Path, view: SearchView) -> Opened {
    let (tx, rx) = mpsc::channel();
    let scope = space.find(scope).unwrap();
    let search = Search::open(space, scope, view, move |e| {
        let _ = tx.send(e);
    });
    Opened { search, rx }
}

fn open(dir: &Path, view: SearchView) -> Opened {
    search_in(Space::open(dir, |_| {}), dir, view)
}

impl Opened {
    fn next(&self, wait: Duration) -> Result<Status, RecvTimeoutError> {
        match self.rx.recv_timeout(wait)? {
            SearchEvent::Status { version, total, hidden, read, unreadable, phase, finished_ms, .. } => {
                Ok(Status { version, total, hidden, read, unreadable, phase, finished_ms })
            }
            event => panic!("{event:?}"),
        }
    }

    fn until(&self, wanted: impl Fn(&Status) -> bool) -> Status {
        let deadline = Instant::now() + WAIT;
        let mut last = None;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let status = self.next(left).unwrap_or_else(|_| panic!("cuối cùng: {last:?}"));
            if wanted(&status) {
                return status;
            }
            last = Some(status);
        }
    }

    fn done(&self) -> Status {
        self.until(|s| s.phase == Phase::Done)
    }

    fn rows(&self) -> Vec<Row> {
        self.search.page(0, 500).rows
    }

    fn names(&self) -> Vec<String> {
        self.rows().into_iter().map(|r| r.name).collect()
    }
}

fn write(path: PathBuf, len: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![0u8; len]).unwrap();
}

fn hide(path: &Path) {
    let done = std::process::Command::new("attrib").arg("+h").arg(path).output().unwrap();
    assert!(done.status.success());
}

/// `Docs\Quý 1\Kế hoạch.docx` 10 bytes, `ke.txt` 5, `khác.txt` 1.
fn sample() -> (TempDir, PathBuf) {
    let d = tempdir().unwrap();
    let root = d.path().join("root");
    write(root.join(r"Docs\Quý 1\Kế hoạch.docx"), 10);
    write(root.join("ke.txt"), 5);
    write(root.join("khác.txt"), 1);
    (d, root)
}

#[test]
fn results_arrive_then_finish() {
    let (_d, root) = sample();
    let opened = open(&root, view("ke"));
    let status = opened.done();
    assert_eq!((status.total, status.hidden, status.read, status.unreadable), (2, 0, 5, 0));
    assert!(status.finished_ms.is_some());
    let rows = opened.rows();
    let folders: Vec<_> = rows.iter().map(|r| (r.name.as_str(), r.folder.as_deref())).collect();
    assert_eq!(folders, [("ke.txt", Some("")), ("Kế hoạch.docx", Some(r"Docs\Quý 1"))]);
    let deep = &rows[1];
    assert_eq!((deep.ext.as_str(), deep.kind, deep.size, deep.cloud_only), ("docx", Kind::File, Some(10), false));
    assert!(deep.modified_ms > 0);
    let search = &opened.search;
    assert_eq!(search.path_of(deep.id).unwrap(), root.join(r"Docs\Quý 1\Kế hoạch.docx"));
    assert_eq!(search.names_of(&[deep.id, u32::MAX]), ["Kế hoạch.docx"]);
    assert_eq!(search.ids_in(1, 9), [deep.id]);
    assert!(search.ids_in(2, 9).is_empty() && search.ids_in(1, 0).is_empty());
    assert_eq!(search.page(1, 1).rows.len(), 1);

    // Empty query: no results yet, but still scans.
    search.set_view(view("")).unwrap();
    let status = opened.until(|s| s.total == 0);
    assert_eq!((status.read, status.phase), (5, Phase::Done));
    // Folders are also included in results and come first.
    let sort = SearchView { key: SortKey::Size, desc: true, ..view("folder: | ke") };
    let version = search.set_view(sort).unwrap();
    assert_eq!(search.page(0, 9).version, version);
    assert_eq!(opened.names(), ["Quý 1", "Docs", "Kế hoạch.docx", "ke.txt"]);
    assert_eq!(opened.rows()[0].size, None);
}

#[test]
fn a_bad_query_keeps_the_results() {
    let (_d, root) = sample();
    let opened = open(&root, view("size:abc"));
    assert_eq!(opened.done().total, 0);
    let version = opened.search.set_view(view("ke")).unwrap();
    let error = opened.search.set_view(view("size:abc")).unwrap_err();
    assert_eq!(error.code, ErrorCode::Invalid);
    let page = opened.search.page(0, 9);
    assert_eq!((page.version, page.total, page.rows.len()), (version, 2, 2));
}

#[test]
fn typing_narrows_and_widens() {
    let (_d, root) = sample();
    let opened = open(&root, view("k"));
    opened.done();
    assert_eq!(opened.names(), ["ke.txt", "Kế hoạch.docx", "khác.txt"]);
    for (query, expected) in [
        ("ke", vec!["ke.txt", "Kế hoạch.docx"]),
        ("ke h", vec!["Kế hoạch.docx"]),
        ("ke", vec!["ke.txt", "Kế hoạch.docx"]),
        ("ke !docx", vec!["ke.txt"]),
        (r"1\k", vec!["Kế hoạch.docx"]),
    ] {
        opened.search.set_view(view(query)).unwrap();
        assert_eq!(opened.names(), expected, "{query}");
    }
}

#[test]
fn hidden_matches_are_counted() {
    let (_d, root) = sample();
    write(root.join(r"ẩn\ke 2.txt"), 1);
    hide(&root.join("ẩn"));
    let opened = open(&root, view("ke"));
    let status = opened.done();
    assert_eq!((status.total, status.hidden), (2, 1));
    let search = &opened.search;
    search.set_view(SearchView { show_hidden: true, ..view("ke") }).unwrap();
    let status = opened.until(|s| s.total == 3);
    assert_eq!(status.hidden, 0);
    let id = opened.rows().iter().find(|r| r.name == "ke 2.txt").unwrap().id;
    assert_eq!(search.visible(&[id]), [id]);
    search.set_view(view("ke")).unwrap();
    assert!(search.visible(&[id]).is_empty());
}

#[test]
fn changes_show_up() {
    let (_d, root) = sample();
    let opened = open(&root, view("ke"));
    let before = opened.done();
    let search = &opened.search;
    let old: Vec<u32> = opened.rows().iter().map(|r| r.id).collect();
    write(root.join(r"Docs\ke 3.txt"), 1);
    let status = opened.until(|s| s.total == 3);
    assert!(status.version > before.version);
    assert_eq!(search.visible(&old), old);

    fs::remove_file(root.join("ke.txt")).unwrap();
    opened.until(|s| s.total == 2);
    let gone = old[0];
    assert!(search.path_of(gone).is_none() && search.visible(&[gone]).is_empty());
    assert_eq!(opened.names(), ["Kế hoạch.docx", "ke 3.txt"].map(String::from).into_iter().rev().collect::<Vec<_>>());

    // Changing size does not change the list, but the row must be re-fetched.
    let version = search.page(0, 1).version;
    write(root.join(r"Docs\ke 3.txt"), 77);
    opened.until(|s| s.version > version);
    let sizes: Vec<_> = opened.rows().iter().map(|r| r.size).collect();
    assert_eq!(sizes, [Some(77), Some(10)]);
}

#[test]
fn searches_only_inside_the_scope() {
    let (_d, root) = sample();
    let space = Space::open(&root, |_| {});
    let deadline = Instant::now() + WAIT;
    while !space.is_complete() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    let docs = root.join("Docs");
    let first = search_in(space.clone(), &docs, view("ke"));
    let status = first.next(WAIT).unwrap();
    assert_eq!((status.phase, status.total, status.read), (Phase::Done, 1, 2));
    assert_eq!(first.rows()[0].folder.as_deref(), Some("Quý 1"));
    first.search.close();

    // Opening another session on the same tree succeeds immediately without rescanning.
    let finished = space.finished_ms();
    let second = search_in(space.clone(), &root, view("ke"));
    let status = second.next(WAIT).unwrap();
    assert_eq!((status.phase, status.total, status.finished_ms), (Phase::Done, 2, finished));
}

#[test]
fn close_is_final() {
    let (_d, root) = sample();
    let opened = open(&root, view("ke"));
    opened.done();
    opened.search.close();
    while opened.rx.try_recv().is_ok() {}
    write(root.join("ke 4.txt"), 1);
    assert!(opened.rx.recv_timeout(Duration::from_secs(1)).is_err());
    // Closing search does not affect the tree.
    assert!(opened.search.space().find(&root.join("ke 4.txt")).is_some());
}

#[test]
fn stop_reports_stopped() {
    let d = tempdir().unwrap();
    for i in 0..300 {
        write(d.path().join(format!(r"{i}\ke.txt")), 1);
    }
    let opened = open(d.path(), view("ke"));
    opened.search.space().stop();
    let status = opened.until(|s| s.phase != Phase::Reading);
    // On a fast machine, scanning may finish before stop takes effect.
    if status.phase == Phase::Stopped {
        assert_eq!(status.finished_ms, None);
        assert!(status.read <= 600);
    }
}

#[test]
fn unreadable_folders_inside_the_scope_are_counted() {
    let (_d, root) = sample();
    write(root.join(r"cấm\ke.txt"), 1);
    let _denied = common::Denied::new(root.join("cấm"));
    let opened = open(&root, view("ke"));
    let status = opened.done();
    assert_eq!((status.unreadable, status.total), (1, 2));
    let docs = search_in(opened.search.space().clone(), &root.join("Docs"), view("ke"));
    assert_eq!(docs.next(WAIT).unwrap().unreadable, 0);
}

fn failed(rx: &Receiver<SearchEvent>) -> ErrorCode {
    let deadline = Instant::now() + WAIT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if let SearchEvent::Failed { error } = rx.recv_timeout(left).expect("không báo lỗi") {
            return error.code;
        }
    }
}

#[test]
fn a_deleted_folder_is_reported() {
    let (_d, root) = sample();
    let space = Space::open(&root, |_| {});
    let whole = search_in(space.clone(), &root, view("ke"));
    whole.done();
    let docs = search_in(space, &root.join("Docs"), view("ke"));
    docs.next(WAIT).unwrap();
    fs::remove_dir_all(root.join("Docs")).unwrap();
    assert_eq!(failed(&docs.rx), ErrorCode::NotFound);

    let whole = open(&root, view("ke"));
    whole.done();
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(failed(&whole.rx), ErrorCode::NotFound);
    assert_eq!(whole.search.page(0, 9).total, 0);
}
