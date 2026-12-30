//! File table rows: open folder, paginate reads, change view, and drag out.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use sfe_core::error::SfeError;
use sfe_core::listing::{ListEvent, Listing, Page, Properties, View};
use sfe_shell::ThumbHost;
use tauri::ipc::Channel;
use tauri::{State, WebviewWindow};

use crate::drag_out;
use crate::sessions::{Sessions, not_found};
use crate::space::Spaces;
use crate::support::blocking;

/// Synchronous so open calls run in order; reading happens on a background thread.
#[tauri::command]
pub fn open_dir(sessions: State<'_, Sessions>, path: String, view: View, on_event: Channel<ListEvent>, pane: Option<u32>) -> u32 {
    sessions.open_folder(pane.unwrap_or(0), &sessions.resolve(&path), view, move |event| {
        let _ = on_event.send(event);
    })
}

#[tauri::command]
pub fn close_dir(sessions: State<'_, Sessions>, spaces: State<'_, Arc<Spaces>>, session: u32) {
    sessions.close(&spaces, session);
}

#[tauri::command(async)]
pub fn rows(sessions: State<'_, Sessions>, session: u32, start: u32, len: u32) -> Result<Page, SfeError> {
    Ok(sessions.get(session)?.page(start, len))
}

#[tauri::command]
pub async fn set_view(sessions: State<'_, Sessions>, thumbs: State<'_, Arc<ThumbHost>>, session: u32, view: View) -> Result<u64, SfeError> {
    let listing = sessions.folder(session)?;
    let thumbs = thumbs.inner().clone();
    blocking(move || {
        if view.key.is_property() {
            // Leave one worker free so thumbnails can still render while reading.
            read_properties(&listing, (thumbs.at_once() - 1).max(1), |path| {
                let read = thumbs.details(path).unwrap_or_default();
                Properties { dimensions: read.dimensions, author: read.author }
            });
        }
        Ok(listing.set_view(view))
    })
    .await
}

/// Reads missing listing properties, `at_once` files at a time. Each file must be opened, so
/// large folders take a while; stops early if the session closes.
fn read_properties(listing: &Listing, at_once: usize, read: impl Fn(&Path) -> Properties + Sync) {
    let missing = listing.missing_properties();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..at_once.min(missing.len()) {
            scope.spawn(|| {
                let mine = std::iter::from_fn(|| missing.get(next.fetch_add(1, Ordering::Relaxed)))
                    .take_while(|_| !listing.is_cancelled())
                    .map(|(name, at, path)| (name.clone(), *at, read(path)));
                // Collect first: `add_properties` holds the listing lock.
                let mine: Vec<_> = mine.collect();
                listing.add_properties(mine);
            });
        }
    });
}

#[tauri::command]
pub fn row_path(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<String, SfeError> {
    let path = sessions.get(session)?.path_of(id).ok_or_else(not_found)?;
    Ok(sessions.remember(path))
}

#[tauri::command(async)]
pub fn find_prefix(sessions: State<'_, Sessions>, session: u32, prefix: String, from: u32) -> Result<Option<u32>, SfeError> {
    Ok(sessions.folder(session)?.find_prefix(&prefix, from))
}

/// Total size of a folder in the listing; `None` if the session closed or is inside a ZIP.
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

#[tauri::command(async)]
pub fn start_drag(
    window: WebviewWindow,
    sessions: State<'_, Sessions>,
    session: u32,
    ids: Vec<u32>,
) -> Result<&'static str, SfeError> {
    drag_out::start(window, sessions.real_paths(session, &ids)?)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering::SeqCst;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use sfe_core::listing::SortKey;

    use super::*;

    fn folder(files: usize) -> (tempfile::TempDir, Arc<Listing>) {
        let d = tempfile::tempdir().unwrap();
        for i in 0..files {
            std::fs::write(d.path().join(format!("{i:02}.jpg")), "x").unwrap();
        }
        let (tx, rx) = channel();
        let listing = Listing::open(d.path(), View::default(), move |e| {
            let _ = tx.send(e);
        });
        while !matches!(rx.recv().unwrap(), ListEvent::Done { .. }) {}
        (d, listing)
    }

    #[test]
    fn properties_are_read_a_few_at_a_time_and_land_on_their_file() {
        let (_d, listing) = folder(20);
        let (busy, peak) = (AtomicUsize::new(0), AtomicUsize::new(0));
        read_properties(&listing, 3, |path| {
            peak.fetch_max(busy.fetch_add(1, SeqCst) + 1, SeqCst);
            std::thread::sleep(Duration::from_millis(20));
            busy.fetch_sub(1, SeqCst);
            // Higher name means smaller image, so sorting by dimensions reverses the name order.
            let i: u32 = path.file_stem().unwrap().to_str().unwrap().parse().unwrap();
            Properties { dimensions: format!("{} x 1", 100 - i), author: String::new() }
        });
        assert_eq!(peak.into_inner(), 3);
        assert!(listing.missing_properties().is_empty());
        listing.set_view(View { key: SortKey::Dimensions, ..View::default() });
        let names: Vec<String> = listing.page(0, 50).rows.into_iter().map(|r| r.name).collect();
        let expected: Vec<String> = (0..20).rev().map(|i| format!("{i:02}.jpg")).collect();
        assert_eq!(names, expected);
    }

    #[test]
    fn a_closed_folder_stops_reading() {
        let (_d, listing) = folder(20);
        let read = AtomicUsize::new(0);
        read_properties(&listing, 2, |_| {
            read.fetch_add(1, SeqCst);
            listing.cancel();
            Properties::default()
        });
        assert!(read.into_inner() <= 2);
    }
}
