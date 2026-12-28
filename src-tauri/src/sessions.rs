//! Các phiên đang mở. Giao diện chỉ cầm số phiên và `id` của dòng; đường dẫn thật ở lại đây.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::listing::{ListEvent, Listing, Page, View};
use sfe_core::path::{MIXED_FOLDERS, is_ambiguous, plain, same_folder};
use sfe_core::search::Search;
use sfe_core::sync::lock;

use crate::space::Spaces;
use crate::zips;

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

    /// Kết quả tìm kiếm: xem lại các mục vừa đụng tới, không chờ Windows báo thay đổi. Thư mục thì
    /// tự thấy.
    pub fn refresh(&self, ids: &[u32]) {
        if let Source::Found(search) = self {
            ids.iter().for_each(|&id| search.space().refresh(id));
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
            return Err(not_found());
        }
        Ok(paths)
    }

    /// Đường dẫn thật của các dòng; giao diện chỉ gửi `id`.
    pub(crate) fn paths(&self, session: u32, ids: &[u32]) -> Result<Vec<PathBuf>, SfeError> {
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

    /// Như `shell_paths`, cho một mục.
    pub(crate) fn shell_path(&self, session: u32, id: u32) -> Result<PathBuf, SfeError> {
        self.shell_paths(session, &[id]).map(|mut paths| paths.remove(0))
    }

    /// File ZIP và thư mục bên trong nó mà phiên này đang xem.
    pub(crate) fn zip_of(&self, session: u32) -> Option<(PathBuf, String)> {
        self.folder(session).ok()?.archive().cloned()
    }

    /// Thư mục đang mở. Kết quả tìm kiếm và bên trong file ZIP không phải một thư mục.
    pub(crate) fn dir(&self, session: u32) -> Result<PathBuf, SfeError> {
        let listing = self.folder(session)?;
        if listing.archive().is_some() {
            return Err(inside_zip());
        }
        Ok(plain(listing.dir()))
    }

    /// Như `dir`, để đưa cho Windows hay chương trình khác.
    pub(crate) fn shell_dir(&self, session: u32) -> Result<PathBuf, SfeError> {
        let dir = self.dir(session)?;
        refuse_ambiguous(std::slice::from_ref(&dir))?;
        Ok(dir)
    }

    /// Đường dẫn thật của các mục, để chép và kéo đi. Mục nằm trong ZIP thì giải nén ra thư mục
    /// tạm trước, rồi trả đường dẫn của bản đó.
    pub(crate) fn real_paths(&self, session: u32, ids: &[u32]) -> Result<Vec<PathBuf>, SfeError> {
        let source = self.get(session)?;
        let Source::Folder(listing) = &source else { return self.shell_paths(session, ids) };
        let Some((archive, inner)) = listing.archive() else { return self.shell_paths(session, ids) };
        let names = listing.names_of(&source.visible(ids));
        if names.is_empty() {
            return Err(not_found());
        }
        zips::unzip_to_temp(archive, inner, &names)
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

pub(crate) fn not_found() -> SfeError {
    SfeError::new(ErrorCode::NotFound, "Không tìm thấy mục này.")
}

pub(crate) fn inside_zip() -> SfeError {
    SfeError::new(ErrorCode::Unsupported, "Mục nằm trong file ZIP: giải nén trước đã.")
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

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
    fn a_folder_windows_would_misread_takes_no_new_items() {
        let d = tempfile::tempdir().unwrap();
        let exact = PathBuf::from(format!(r"\\?\{}\foo.", d.path().display()));
        std::fs::create_dir(&exact).unwrap();
        let sessions = Sessions::default();
        let id = sessions.open_folder(0, &d.path().join("foo."), Default::default(), |_| {});
        let refused = sessions.shell_dir(id).is_err();
        sessions.folder(id).unwrap().cancel();
        let _ = std::fs::remove_dir(&exact);
        assert!(refused);
    }

    #[test]
    fn stale_or_filtered_ids_never_reach_a_command() {
        let sessions = Sessions::default();
        let err = sessions.shell_paths(7, &[0]).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
    }
}
