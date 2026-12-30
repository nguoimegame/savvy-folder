//! Color labels, checksums, duplicate files, and folder comparison.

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

/// Updates labels for renamed or moved files to their new paths. Returns whether anything changed.
fn follow(settings: &mut Settings) -> bool {
    let mut changed = false;
    for at in settings.labels.keys().cloned().collect::<Vec<_>>() {
        let path = Path::new(&at);
        // Still at the same path: record the current file ID (many apps save by replacing the file).
        if let Some(id) = fileid::id_of(path) {
            changed |= settings.label_ids.insert(at.clone(), id.clone()) != Some(id);
            continue;
        }
        let Some(id) = settings.label_ids.get(&at) else { continue };
        let Some(found) = fileid::find(id, path) else { continue };
        let to = key(&found);
        // Keep intact while in the Recycle Bin so restoring brings the label back.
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
        // If saving settings fails, re-resolve next time.
        let _ = change_settings(|saved| {
            follow(saved);
        });
    }
    settings.labels
}

/// Removes the label when `color` is `None`.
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

/// Normalizes `c:\...` to `C:\...`.
fn drive_upper(path: &str) -> String {
    let mut chars: Vec<char> = path.chars().collect();
    if chars.get(1) == Some(&':') {
        chars[0] = chars[0].to_ascii_uppercase();
    }
    chars.into_iter().collect()
}

/// Labeled items under `path` (including subfolders); missing items are skipped.
fn labelled_in(labels: &std::collections::BTreeMap<String, String>, path: &Path, color: Option<&str>) -> Vec<FoundFile> {
    let below = format!("{}\\", key(path));
    labels
        .iter()
        .filter(|(at, has)| at.starts_with(&below) && color.is_none_or(|c| c == has.as_str()))
        .filter_map(|(at, _)| {
            let at = PathBuf::from(at);
            // Keys are lowercased; recover the exact casing from disk.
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

/// Most recent duplicate scan: delete commands may only target these files.
#[derive(Default)]
pub struct Duplicates(pub(crate) Mutex<Vec<Vec<PathBuf>>>, AtomicU64);

impl Duplicates {
    /// Allocates a sequence number for a scan.
    fn start(&self) -> u64 {
        self.1.fetch_add(1, SeqCst) + 1
    }

    /// Ignore a late older scan: the user is selecting from the newer result.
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

/// More than this takes too long in one pass; subsequent runs continue from the cache.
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
    /// The image to keep comes first in each group.
    groups: Vec<Vec<SimilarFile>>,
    complete: bool,
}

/// Pictures beneath `root`, with what `read` found in each. Results are cached, so a run cut short
/// continues where it stopped. The last value tells whether the folder was too large to walk.
fn read_pictures<T>(
    root: &Path,
    cache: &str,
    read: impl FnOnce(&[PathBuf], &mut dyn FnMut(PathBuf, Option<T>)) -> Result<bool, SfeError>,
) -> Result<(Vec<smart::Doc>, Cache<Option<T>>, bool), SfeError>
where
    T: Serialize + for<'de> serde::Deserialize<'de> + Clone,
{
    let pictures: Vec<&str> = smart::PICTURES.iter().copied().filter(|e| *e != "pdf").collect();
    let (mut docs, cut) = smart::collect(root, &pictures, smart::WALKED, true);
    // The Shell resolves these names to different files, so never suggest them for deletion.
    docs.retain(|d| !is_ambiguous(&d.path));
    let mut cache: Cache<Option<T>> = Cache::open(cache);
    let unread: Vec<PathBuf> = docs.iter().filter(|d| cache.get(d).is_none()).take(HASHED_AT_ONCE).map(|d| d.path.clone()).collect();
    if !unread.is_empty() {
        let by_path: std::collections::HashMap<&Path, &smart::Doc> = docs.iter().map(|d| (d.path.as_path(), d)).collect();
        let mut got = 0;
        let done = read(&unread, &mut |path, found| {
            got += 1;
            if let Some(doc) = by_path.get(path.as_path()) {
                cache.put(doc, found);
            }
        });
        // First image hit the timeout: mark it unreadable so we don't stall on it every time.
        if matches!(done, Ok(false)) && got == 0 {
            if let Some(doc) = by_path.get(unread[0].as_path()) {
                cache.put(doc, None);
            }
        }
        cache.save();
        done?;
    }
    Ok((docs, cache, cut))
}

#[tauri::command]
pub async fn find_similar(sessions: State<'_, Sessions>, duplicates: State<'_, Duplicates>, path: String) -> Result<SimilarFound, SfeError> {
    let order = duplicates.start();
    // Windows Storage rejects "/" and `\\?\`: caching it as "unreadable" would skip the image forever.
    let root: PathBuf = plain(&sessions.resolve(&path)).components().collect();
    let exe = host_exe()?;
    let (found, complete) = blocking({
        let root = root.clone();
        move || {
            let (docs, cache, cut) = read_pictures(&root, "phash.json", |unread, got| sfe_shell::phash(&exe, unread, Duration::from_secs(90), got))?;
            let prints: Vec<(&smart::Doc, Print)> = docs.iter().filter_map(|d| Some((d, (*cache.get(d)?)?))).collect();
            let complete = !cut && docs.iter().all(|d| cache.get(d).is_some());
            let items: Vec<(Print, u64)> = prints.iter().map(|(doc, print)| (*print, doc.size)).collect();
            let found: Vec<Vec<(PathBuf, u64, Print)>> = similar::group(&items).into_iter().map(|g| g.into_iter().map(|i| (prints[i].0.path.clone(), prints[i].0.size, prints[i].1)).collect()).collect();
            Ok((found, complete))
        }
    })
    .await?;
    // Deletion shares the duplicate-file path: only suggested files can be deleted, keeping at least
    // one per group.
    duplicates.keep(order, found.iter().map(|g| g.iter().map(|f| f.0.clone()).collect()).collect())?;
    let shown = |p: &Path| p.strip_prefix(&root).unwrap_or(p).to_string_lossy().into_owned();
    let groups = found.iter().map(|g| g.iter().map(|(path, size, print)| SimilarFile { path: shown(path), size: *size, width: print.width, height: print.height }).collect()).collect();
    Ok(SimilarFound { groups, complete })
}

/// Most recent list of blurry or dark pictures: delete commands may only target these.
#[derive(Default)]
pub struct PoorPhotos(Duplicates);

impl PoorPhotos {
    pub(crate) fn chosen(&self, chosen: &[usize]) -> Vec<PathBuf> {
        let held = lock(&self.0.0);
        let files = held.first().map_or(&[][..], Vec::as_slice);
        files.iter().enumerate().filter(|(i, _)| chosen.contains(i)).map(|(_, path)| path.clone()).collect()
    }
}

#[derive(Serialize)]
pub struct PoorPhoto {
    path: String,
    size: u64,
    /// Otherwise it is blurry.
    dark: bool,
}

#[derive(Serialize)]
pub struct PoorPhotosFound {
    photos: Vec<PoorPhoto>,
    complete: bool,
}

#[tauri::command]
pub async fn find_poor_photos(sessions: State<'_, Sessions>, found: State<'_, PoorPhotos>, path: String) -> Result<PoorPhotosFound, SfeError> {
    let order = found.0.start();
    let root: PathBuf = plain(&sessions.resolve(&path)).components().collect();
    let exe = host_exe()?;
    let (photos, complete) = blocking({
        let root = root.clone();
        move || {
            let (docs, cache, cut) = read_pictures(&root, "quality.json", |unread, got| sfe_shell::quality(&exe, unread, Duration::from_secs(90), got))?;
            let complete = !cut && docs.iter().all(|d| cache.get(d).is_some());
            let poor = docs.iter().filter_map(|d| {
                let look = (*cache.get(d)?)?;
                (look.dark() || look.blurry()).then(|| (d.path.clone(), d.size, look.dark()))
            });
            Ok((poor.collect::<Vec<_>>(), complete))
        }
    })
    .await?;
    found.0.keep(order, vec![photos.iter().map(|p| p.0.clone()).collect()])?;
    let shown = |p: &Path| p.strip_prefix(&root).unwrap_or(p).to_string_lossy().into_owned();
    Ok(PoorPhotosFound { photos: photos.iter().map(|(path, size, dark)| PoorPhoto { path: shown(path), size: *size, dark: *dark }).collect(), complete })
}

#[tauri::command]
pub async fn poor_photo_thumb(thumbs: State<'_, std::sync::Arc<ThumbHost>>, found: State<'_, PoorPhotos>, index: usize) -> Result<Option<String>, SfeError> {
    let Some(path) = found.chosen(&[index]).pop() else { return Ok(None) };
    let thumbs = thumbs.inner().clone();
    blocking(move || Ok(thumbs.image(&path, 128, false))).await
}

/// Thumbnail for a file from the latest scan results.
#[tauri::command]
pub async fn similar_thumb(thumbs: State<'_, std::sync::Arc<ThumbHost>>, duplicates: State<'_, Duplicates>, group: usize, index: usize) -> Result<Option<String>, SfeError> {
    let Some(path) = lock(&duplicates.0).get(group).and_then(|g| g.get(index)).cloned() else { return Ok(None) };
    let thumbs = thumbs.inner().clone();
    blocking(move || Ok(thumbs.image(&path, 128, false))).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionFile {
    name: String,
    size: u64,
    modified_ms: i64,
}

#[derive(Serialize)]
pub struct VersionsFound {
    /// Most recently modified version comes first in each group.
    groups: Vec<Vec<VersionFile>>,
}

#[derive(Serialize)]
pub struct VersionDiff {
    lines: Vec<versions::Line>,
    cut: bool,
    /// Byte-for-byte identical. Matching text isn't enough: formatting, images, or uncompared parts
    /// may differ.
    identical: bool,
}

#[tauri::command]
pub async fn find_versions(sessions: State<'_, Sessions>, duplicates: State<'_, Duplicates>, path: String) -> Result<VersionsFound, SfeError> {
    let order = duplicates.start();
    let root: PathBuf = plain(&sessions.resolve(&path)).components().collect();
    let found = blocking(move || {
        let (mut docs, _) = smart::collect(&root, &versions::DOCUMENTS, smart::WALKED, false);
        docs.retain(|d| !is_ambiguous(&d.path));
        let names: Vec<(String, i64)> = docs.iter().map(|d| (d.path.file_name().unwrap_or_default().to_string_lossy().into_owned(), d.modified_ms)).collect();
        let listed: Vec<(&str, i64)> = names.iter().map(|(name, modified)| (name.as_str(), *modified)).collect();
        Ok(versions::group(&listed)
            .into_iter()
            .map(|g| g.into_iter().map(|i| (docs[i].path.clone(), VersionFile { name: names[i].0.clone(), size: docs[i].size, modified_ms: names[i].1 })).collect::<Vec<_>>())
            .collect::<Vec<_>>())
    })
    .await?;
    // Deletion shares the duplicate-file path: only listed files can be deleted, keeping at least
    // one per group.
    duplicates.keep(order, found.iter().map(|g| g.iter().map(|f| f.0.clone()).collect()).collect())?;
    Ok(VersionsFound { groups: found.into_iter().map(|g| g.into_iter().map(|f| f.1).collect()).collect() })
}

/// Skip comparing files above this size: treat equality as unknown.
fn same_bytes(a: &Path, b: &Path) -> bool {
    let size = |p: &Path| std::fs::metadata(exact(p)).map(|m| m.len()).ok();
    size(a).is_some_and(|n| n <= 50 << 20 && size(b) == Some(n)) && matches!((std::fs::read(exact(a)), std::fs::read(exact(b))), (Ok(a), Ok(b)) if a == b)
}

/// Diffs the text of two files from the latest scan results, from `older` to `newer`.
#[tauri::command]
pub async fn diff_versions(duplicates: State<'_, Duplicates>, group: usize, older: usize, newer: usize) -> Result<VersionDiff, SfeError> {
    let pair = lock(&duplicates.0).get(group).and_then(|g| Some((g.get(older)?.clone(), g.get(newer)?.clone())));
    let Some((old, new)) = pair else { return Err(SfeError::new(ErrorCode::NotFound, "Không tìm thấy mục này.")) };
    blocking(move || {
        // Excel: only text is extracted, not cell numbers, so a diff would report equal even if numbers
        // changed.
        let readable = |p: &Path| p.extension().is_some_and(|e| !e.eq_ignore_ascii_case("xlsx") && smart::TEXTS.iter().any(|t| e.eq_ignore_ascii_case(t)));
        if !readable(&old) {
            return Err(SfeError::new(ErrorCode::Invalid, "Không so được chữ của loại file này."));
        }
        let (old_text, new_text) = (smart::read_part(&old), smart::read_part(&new));
        // Reporting unreadable files as "identical" would cause accidental deletion.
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

/// URL the file was downloaded from, or its referring page.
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

/// Other files in the same folder downloaded from the same site.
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

/// Files selected for deletion. If an entire group is selected, its first item is kept.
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
        // Temp directories may use short 8.3 names, so compare using full paths.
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
