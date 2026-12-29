//! Nhãn màu, mã băm, file trùng và so sánh thư mục.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::Duration;

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::path::{exact, is_ambiguous, key, long, plain};
use sfe_core::fileid;
use sfe_core::settings::{Settings, data_dir, load_settings};
use sfe_core::similar::{self, Print};
use sfe_core::versions;
use sfe_core::zone;
use sfe_shell::ThumbHost;
use sfe_core::sync::lock;
use tauri::State;

use crate::found::{Found, FoundFile};
use crate::sessions::Sessions;
use crate::smart::{self, Cache};
use crate::support::{blocking, change_settings, host_exe};

const COLORS: [&str; 6] = ["red", "orange", "yellow", "green", "blue", "purple"];

/// Đưa nhãn của những file đã đổi tên hay chuyển chỗ sang đường dẫn mới. Trả về có đổi gì không.
fn follow(settings: &mut Settings) -> bool {
    let mut changed = false;
    for at in settings.labels.keys().cloned().collect::<Vec<_>>() {
        let path = Path::new(&at);
        // Còn ở chỗ cũ: ghi mã file hiện giờ (nhiều app lưu file bằng cách thay file mới).
        if let Some(id) = fileid::id_of(path) {
            changed |= settings.label_ids.insert(at.clone(), id.clone()) != Some(id);
            continue;
        }
        let Some(id) = settings.label_ids.get(&at) else { continue };
        let Some(found) = fileid::find(id, path) else { continue };
        let to = key(&found);
        // Đang ở Thùng rác thì giữ nguyên, để khôi phục là có lại nhãn.
        if to == at || to.contains(r"\$recycle.bin\") || settings.labels.contains_key(&to) {
            continue;
        }
        if let (Some(color), Some(id)) = (settings.labels.remove(&at), settings.label_ids.remove(&at)) {
            settings.labels.insert(to.clone(), color);
            settings.label_ids.insert(to, id);
            changed = true;
        }
    }
    changed
}

#[tauri::command(async)]
pub fn labels() -> std::collections::BTreeMap<String, String> {
    let mut settings = load_settings(&data_dir());
    if follow(&mut settings) {
        // Không ghi được cài đặt thì lần sau tìm lại.
        let _ = change_settings(|saved| {
            follow(saved);
        });
    }
    settings.labels
}

/// `color` là `None` thì bỏ nhãn.
#[tauri::command]
pub async fn set_labels(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>, color: Option<String>) -> Result<(), SfeError> {
    if color.as_deref().is_some_and(|c| !COLORS.contains(&c)) {
        return Err(SfeError::new(ErrorCode::Invalid, "Không có màu nhãn này."));
    }
    let paths = sessions.shell_paths(session, &ids)?;
    blocking(move || {
        change_settings(|settings| {
            for path in &paths {
                match &color {
                    Some(color) => settings.labels.insert(key(path), color.clone()),
                    None => settings.labels.remove(&key(path)),
                };
                match color.as_ref().and_then(|_| fileid::id_of(path)) {
                    Some(id) => settings.label_ids.insert(key(path), id),
                    None => settings.label_ids.remove(&key(path)),
                };
            }
        })
    })
    .await
}

/// `c:\...` thành `C:\...`.
fn drive_upper(path: &str) -> String {
    let mut chars: Vec<char> = path.chars().collect();
    if chars.get(1) == Some(&':') {
        chars[0] = chars[0].to_ascii_uppercase();
    }
    chars.into_iter().collect()
}

/// Các mục có nhãn nằm trong `path` (kể cả thư mục con), mục đã mất thì bỏ qua.
fn labelled_in(labels: &std::collections::BTreeMap<String, String>, path: &Path, color: Option<&str>) -> Vec<FoundFile> {
    let below = format!("{}\\", key(path));
    labels
        .iter()
        .filter(|(at, has)| at.starts_with(&below) && color.is_none_or(|c| c == has.as_str()))
        .filter_map(|(at, _)| {
            let at = PathBuf::from(at);
            // Khóa đã bị viết thường; lấy lại tên đúng như trên đĩa.
            let at = long(&at).map(|p| plain(&p)).unwrap_or(at);
            let found = FoundFile::read(&at)?;
            Some(FoundFile { folder: drive_upper(&found.folder), ..found })
        })
        .collect()
}

#[tauri::command]
pub async fn labelled(sessions: State<'_, Sessions>, path: String, color: Option<String>) -> Result<Found, SfeError> {
    let root = sessions.resolve(&path);
    blocking(move || Ok(Found { files: labelled_in(&load_settings(&data_dir()).labels, &root, color.as_deref()), complete: true })).await
}

#[derive(Serialize)]
pub struct Hashes {
    md5: String,
    sha256: String,
}

#[tauri::command]
pub async fn file_hashes(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<Hashes, SfeError> {
    let path = sessions.shell_path(session, id)?;
    blocking(move || {
        let (md5, sha256) = sfe_core::hashes::hashes(&path).map_err(|e| SfeError::from_io(&e))?;
        Ok(Hashes { md5, sha256 })
    })
    .await
}

/// Lần tìm trùng gần nhất: lệnh xóa chỉ được chỉ vào những file này.
#[derive(Default)]
pub struct Duplicates(pub(crate) Mutex<Vec<Vec<PathBuf>>>, AtomicU64);

impl Duplicates {
    /// Cấp số cho một lần tìm.
    fn start(&self) -> u64 {
        self.1.fetch_add(1, SeqCst) + 1
    }

    /// Lần tìm cũ về muộn không được ghi đè: người dùng đang chọn trên kết quả của lần mới.
    fn keep(&self, order: u64, groups: Vec<Vec<PathBuf>>) -> Result<(), SfeError> {
        let mut held = lock(&self.0);
        if self.1.load(SeqCst) != order {
            return Err(SfeError::new(ErrorCode::NotFound, "Đã có lần tìm mới hơn."));
        }
        *held = groups;
        Ok(())
    }
}

#[derive(Serialize)]
pub struct DuplicateGroup {
    size: u64,
    files: Vec<String>,
}

#[derive(Serialize)]
pub struct DuplicateFound {
    groups: Vec<DuplicateGroup>,
    complete: bool,
}

#[tauri::command]
pub async fn find_duplicates(sessions: State<'_, Sessions>, duplicates: State<'_, Duplicates>, path: String) -> Result<DuplicateFound, SfeError> {
    let order = duplicates.start();
    let root = sessions.resolve(&path);
    let found = blocking({
        let root = root.clone();
        move || Ok(sfe_core::duplicates::find(&root, &AtomicBool::new(false)))
    })
    .await?;
    duplicates.keep(order, found.groups.iter().map(|g| g.files.iter().map(|f| f.path.clone()).collect()).collect())?;
    let shown = |p: &Path| p.strip_prefix(&root).unwrap_or(p).to_string_lossy().into_owned();
    Ok(DuplicateFound {
        groups: found.groups.iter().map(|g| DuplicateGroup { size: g.size, files: g.files.iter().map(|f| shown(&f.path)).collect() }).collect(),
        complete: found.complete,
    })
}

/// Nhiều hơn thế này thì một lần chờ quá lâu; lần sau đọc tiếp nhờ bộ nhớ đệm.
const HASHED_AT_ONCE: usize = 2000;

#[derive(Serialize)]
pub struct SimilarFile {
    path: String,
    size: u64,
    width: u32,
    height: u32,
}

#[derive(Serialize)]
pub struct SimilarFound {
    /// Tấm nên giữ đứng đầu mỗi nhóm.
    groups: Vec<Vec<SimilarFile>>,
    complete: bool,
}

#[tauri::command]
pub async fn find_similar(sessions: State<'_, Sessions>, duplicates: State<'_, Duplicates>, path: String) -> Result<SimilarFound, SfeError> {
    let order = duplicates.start();
    // Windows Storage không nhận "/" hay `\\?\`: nhớ nhầm là "không đọc được" thì ảnh bị bỏ qua mãi.
    let root: PathBuf = plain(&sessions.resolve(&path)).components().collect();
    let exe = host_exe()?;
    let (found, complete) = blocking({
        let root = root.clone();
        move || {
            let pictures: Vec<&str> = smart::PICTURES.iter().copied().filter(|e| *e != "pdf").collect();
            let (mut docs, cut) = smart::collect(&root, &pictures, smart::WALKED, true);
            // Shell hiểu các tên này thành file khác, nên không được đề xuất xóa.
            docs.retain(|d| !is_ambiguous(&d.path));
            let mut cache: Cache<Option<Print>> = Cache::open("phash.json");
            let unread: Vec<PathBuf> = docs.iter().filter(|d| cache.get(d).is_none()).take(HASHED_AT_ONCE).map(|d| d.path.clone()).collect();
            if !unread.is_empty() {
                let by_path: std::collections::HashMap<&Path, &smart::Doc> = docs.iter().map(|d| (d.path.as_path(), d)).collect();
                let mut got = 0;
                let read = sfe_shell::phash(&exe, &unread, Duration::from_secs(90), |path, print| {
                    got += 1;
                    if let Some(doc) = by_path.get(path.as_path()) {
                        cache.put(doc, print);
                    }
                });
                // Ảnh đầu làm hết cả giờ: nhớ là không đọc được, kẻo lần nào cũng kẹt ở nó.
                if matches!(read, Ok(false)) && got == 0 {
                    if let Some(doc) = by_path.get(unread[0].as_path()) {
                        cache.put(doc, None);
                    }
                }
                cache.save();
                read?;
            }
            let prints: Vec<(&smart::Doc, Print)> = docs.iter().filter_map(|d| Some((d, (*cache.get(d)?)?))).collect();
            let complete = !cut && docs.iter().all(|d| cache.get(d).is_some());
            let items: Vec<(Print, u64)> = prints.iter().map(|(doc, print)| (*print, doc.size)).collect();
            let found: Vec<Vec<(PathBuf, u64, Print)>> = similar::group(&items).into_iter().map(|g| g.into_iter().map(|i| (prints[i].0.path.clone(), prints[i].0.size, prints[i].1)).collect()).collect();
            Ok((found, complete))
        }
    })
    .await?;
    // Xóa đi qua cùng đường với file trùng: chỉ xóa được file đã đề xuất, mỗi nhóm giữ ít nhất một.
    duplicates.keep(order, found.iter().map(|g| g.iter().map(|f| f.0.clone()).collect()).collect())?;
    let shown = |p: &Path| p.strip_prefix(&root).unwrap_or(p).to_string_lossy().into_owned();
    let groups = found.iter().map(|g| g.iter().map(|(path, size, print)| SimilarFile { path: shown(path), size: *size, width: print.width, height: print.height }).collect()).collect();
    Ok(SimilarFound { groups, complete })
}

/// Ảnh nhỏ của một file trong kết quả vừa tìm.
#[tauri::command]
pub async fn similar_thumb(thumbs: State<'_, std::sync::Arc<ThumbHost>>, duplicates: State<'_, Duplicates>, group: usize, index: usize) -> Result<Option<String>, SfeError> {
    let Some(path) = lock(&duplicates.0).get(group).and_then(|g| g.get(index)).cloned() else { return Ok(None) };
    let thumbs = thumbs.inner().clone();
    blocking(move || Ok(thumbs.image(&path, 128, false))).await
}

const DOCUMENTS: [&str; 17] = ["doc", "docx", "docm", "xls", "xlsx", "xlsm", "ppt", "pptx", "odt", "ods", "odp", "pdf", "txt", "md", "rtf", "csv", "psd"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionFile {
    name: String,
    size: u64,
    modified_ms: i64,
}

#[derive(Serialize)]
pub struct VersionsFound {
    /// Bản mới sửa nhất đứng đầu mỗi nhóm.
    groups: Vec<Vec<VersionFile>>,
}

#[derive(Serialize)]
pub struct VersionDiff {
    lines: Vec<versions::Line>,
    cut: bool,
    /// Hai file giống nhau từng byte. Chữ giống nhau thì chưa chắc: còn định dạng, ảnh, phần chưa so.
    identical: bool,
}

#[tauri::command]
pub async fn find_versions(sessions: State<'_, Sessions>, duplicates: State<'_, Duplicates>, path: String) -> Result<VersionsFound, SfeError> {
    let order = duplicates.start();
    let root: PathBuf = plain(&sessions.resolve(&path)).components().collect();
    let found = blocking(move || {
        let (mut docs, _) = smart::collect(&root, &DOCUMENTS, smart::WALKED, false);
        docs.retain(|d| !is_ambiguous(&d.path));
        let names: Vec<(String, i64)> = docs.iter().map(|d| (d.path.file_name().unwrap_or_default().to_string_lossy().into_owned(), d.modified_ms)).collect();
        let listed: Vec<(&str, i64)> = names.iter().map(|(name, modified)| (name.as_str(), *modified)).collect();
        Ok(versions::group(&listed)
            .into_iter()
            .map(|g| g.into_iter().map(|i| (docs[i].path.clone(), VersionFile { name: names[i].0.clone(), size: docs[i].size, modified_ms: names[i].1 })).collect::<Vec<_>>())
            .collect::<Vec<_>>())
    })
    .await?;
    // Xóa đi qua cùng đường với file trùng: chỉ xóa được file đã liệt kê, mỗi nhóm giữ ít nhất một.
    duplicates.keep(order, found.iter().map(|g| g.iter().map(|f| f.0.clone()).collect()).collect())?;
    Ok(VersionsFound { groups: found.into_iter().map(|g| g.into_iter().map(|f| f.1).collect()).collect() })
}

/// File quá lớn thì không đọc để so: coi như chưa biết có giống không.
fn same_bytes(a: &Path, b: &Path) -> bool {
    let size = |p: &Path| std::fs::metadata(exact(p)).map(|m| m.len()).ok();
    size(a).is_some_and(|n| n <= 50 << 20 && size(b) == Some(n)) && matches!((std::fs::read(exact(a)), std::fs::read(exact(b))), (Ok(a), Ok(b)) if a == b)
}

/// So phần chữ của hai file trong kết quả vừa tìm, từ `older` sang `newer`.
#[tauri::command]
pub async fn diff_versions(duplicates: State<'_, Duplicates>, group: usize, older: usize, newer: usize) -> Result<VersionDiff, SfeError> {
    let pair = lock(&duplicates.0).get(group).and_then(|g| Some((g.get(older)?.clone(), g.get(newer)?.clone())));
    let Some((old, new)) = pair else { return Err(SfeError::new(ErrorCode::NotFound, "Không tìm thấy mục này.")) };
    blocking(move || {
        // Excel: chỉ đọc được chữ, không đọc số trong ô, nên so sẽ báo giống nhau trong khi số đã đổi.
        let readable = |p: &Path| p.extension().is_some_and(|e| !e.eq_ignore_ascii_case("xlsx") && smart::TEXTS.iter().any(|t| e.eq_ignore_ascii_case(t)));
        if !readable(&old) {
            return Err(SfeError::new(ErrorCode::Invalid, "Không so được chữ của loại file này."));
        }
        let (old_text, new_text) = (smart::read_part(&old), smart::read_part(&new));
        // Không đọc được mà báo "giống nhau" thì người dùng xóa nhầm.
        if old_text.0.is_empty() || new_text.0.is_empty() {
            return Err(SfeError::new(ErrorCode::Io, "Không đọc được chữ trong file."));
        }
        let (lines, cut) = versions::diff_lines((&old_text.0, old_text.1), (&new_text.0, new_text.1));
        let identical = lines.is_empty() && same_bytes(&old, &new);
        Ok(VersionDiff { lines, cut, identical })
    })
    .await
}

#[derive(Serialize)]
pub struct FileSource {
    url: String,
    site: String,
}

/// Địa chỉ file được tải về, hay trang đã dẫn tới nó.
#[tauri::command]
pub async fn file_source(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<Option<FileSource>, SfeError> {
    let Ok(path) = sessions.shell_path(session, id) else { return Ok(None) };
    blocking(move || {
        Ok(zone::source_of(&path).and_then(|found| {
            let url = if found.url.is_empty() { found.referrer } else { found.url };
            Some(FileSource { site: zone::site(&url)?, url })
        }))
    })
    .await
}

#[derive(Serialize)]
pub struct SameSource {
    name: String,
    folder: String,
}

/// Các file khác trong cùng thư mục tải từ cùng một trang.
#[tauri::command]
pub async fn same_source(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<Vec<SameSource>, SfeError> {
    let path = sessions.shell_path(session, id)?;
    blocking(move || {
        let Some(mine) = zone::source_of(&path) else { return Ok(Vec::new()) };
        let Some(site) = zone::site(if mine.url.is_empty() { &mine.referrer } else { &mine.url }) else { return Ok(Vec::new()) };
        let Some(dir) = path.parent() else { return Ok(Vec::new()) };
        let folder = plain(dir).to_string_lossy().into_owned();
        let mut found: Vec<SameSource> = std::fs::read_dir(exact(dir))
            .map_err(|e| SfeError::from_io(&e))?
            .flatten()
            .take(smart::WALKED)
            .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()) && Some(entry.file_name().as_os_str()) != path.file_name())
            .filter(|entry| zone::source_of(&dir.join(entry.file_name())).is_some_and(|theirs| zone::comes_from(&theirs, &site)))
            .map(|entry| SameSource { name: entry.file_name().to_string_lossy().into_owned(), folder: folder.clone() })
            .take(50)
            .collect();
        found.sort_by_key(|f| f.name.to_lowercase());
        Ok(found)
    })
    .await
}

/// Các file được chọn để xóa. Nhóm nào bị chọn hết thì bản đầu được giữ lại.
pub(crate) fn chosen_copies(groups: &[Vec<PathBuf>], chosen: &[(usize, usize)]) -> Vec<PathBuf> {
    groups
        .iter()
        .enumerate()
        .flat_map(|(g, files)| {
            let mut picked: Vec<usize> = (0..files.len()).filter(|&f| chosen.contains(&(g, f))).collect();
            if picked.len() == files.len() {
                picked.remove(0);
            }
            picked.into_iter().map(move |f| files[f].clone())
        })
        .collect()
}

#[tauri::command]
pub async fn compare_folders(sessions: State<'_, Sessions>, left: String, right: String) -> Result<Comparison, SfeError> {
    let (left, right) = (sessions.resolve(&left), sessions.resolve(&right));
    blocking(move || {
        let found = sfe_core::compare::compare(&left, &right, &AtomicBool::new(false)).map_err(|e| SfeError::from_io(&e))?;
        Ok(Comparison { diffs: found.diffs, complete: found.complete })
    })
    .await
}

#[derive(Serialize)]
pub struct Comparison {
    diffs: Vec<sfe_core::compare::Diff>,
    complete: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_follows_a_renamed_or_moved_file() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("cu.txt"), dir.path().join("sau").join("moi.txt"));
        std::fs::write(&from, "x").unwrap();
        let mut settings = Settings::default();
        settings.labels.insert(key(&from), "red".into());
        follow(&mut settings);
        std::fs::create_dir(dir.path().join("sau")).unwrap();
        std::fs::rename(&from, &to).unwrap();
        assert!(follow(&mut settings));
        // Thư mục tạm có thể viết bằng tên ngắn, nên so theo tên đầy đủ.
        let found = key(&plain(&long(&to).unwrap()));
        assert_eq!(settings.labels.keys().map(|k| key(Path::new(k))).collect::<Vec<_>>(), [found]);
        assert!(!follow(&mut settings));
    }

    #[test]
    fn labels_are_listed_below_a_folder_and_by_color() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Bao Cao.txt");
        std::fs::write(&file, "x").unwrap();
        let labels = [(key(&file), "red".to_string()), (key(&dir.path().join("mat.txt")), "red".to_string())].into();
        assert_eq!(labelled_in(&labels, dir.path(), None).len(), 1);
        assert_eq!(labelled_in(&labels, dir.path(), Some("red"))[0].name, "Bao Cao.txt");
        assert!(labelled_in(&labels, dir.path(), Some("blue")).is_empty());
        assert_eq!(drive_upper("c:\\a"), "C:\\a");
    }

    #[test]
    fn one_copy_of_every_group_is_always_kept() {
        let groups = vec![vec![PathBuf::from("a"), PathBuf::from("b")], vec![PathBuf::from("c"), PathBuf::from("d")]];
        let chosen = chosen_copies(&groups, &[(0, 0), (0, 1), (1, 1), (9, 9)]);
        assert_eq!(chosen, [PathBuf::from("b"), PathBuf::from("d")]);
    }
}
