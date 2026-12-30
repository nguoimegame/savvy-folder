//! Copy multiple files sequentially with pause and cancel support.

use std::ffi::OsStr;
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use crate::attributes::{is_cloud_only, is_link};
use crate::fileop::free_name;
use crate::listing::normalize;
use crate::path::{exact, plain};
use crate::win::same_name_ignoring_case;

const CHUNK_SIZE: usize = 1024 * 1024;
const PAUSE_STEP: Duration = Duration::from_millis(100);
const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const MAX_NAME_RETRIES: usize = 1000;

/// Control and track progress of a copy run.
#[derive(Debug, Default)]
pub struct Control {
    pub paused: AtomicBool,
    pub cancelled: AtomicBool,
    pub done_bytes: AtomicU64,
    pub total_bytes: AtomicU64,
}

/// Result after a copy run finishes or is canceled.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    pub created: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
    pub cancelled: bool,
}

/// Sequentially copy files and folders (recursively) from `sources` into `dest`, 1 MiB at a time.
/// Never overwrites: top-level collisions get a new available name; destination files always open
/// with `create_new`. Preserves source modification times. Skips links (symlinks, junctions),
/// skips and reports errors for online-only files to avoid auto-downloads, and refuses to copy a
/// folder into itself or a subfolder.
pub fn copy(sources: &[PathBuf], dest: &Path, control: &Control) -> Outcome {
    copy_with(sources, dest, control, |_, attrs| is_cloud_only(attrs))
}

fn copy_with(
    sources: &[PathBuf],
    dest: &Path,
    control: &Control,
    is_cloud: impl Fn(&Path, u32) -> bool,
) -> Outcome {
    let mut outcome = Outcome::default();
    control.done_bytes.store(0, Ordering::Relaxed);
    control.total_bytes.store(0, Ordering::Relaxed);

    if control.cancelled.load(Ordering::Acquire) {
        outcome.cancelled = true;
        return outcome;
    }
    if sources.is_empty() {
        return outcome;
    }

    match std::fs::metadata(exact(dest)) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => {
            for src in sources {
                outcome.failed.push((src.clone(), "Đích không phải là thư mục.".into()));
            }
            return outcome;
        }
        Err(e) => {
            let reason = format!("Không mở được thư mục đích: {e}");
            for src in sources {
                outcome.failed.push((src.clone(), reason.clone()));
            }
            return outcome;
        }
    }

    let dest_canon = std::fs::canonicalize(exact(dest)).ok();
    let Some(total) = compute_total_bytes(sources, dest, dest_canon.as_deref(), control, &is_cloud) else {
        outcome.cancelled = true;
        return outcome;
    };
    control.total_bytes.store(total, Ordering::Release);

    let mut buf = vec![0u8; CHUNK_SIZE];
    for src in sources {
        if wait_or_cancelled(control) {
            outcome.cancelled = true;
            break;
        }

        let meta = match std::fs::symlink_metadata(exact(src)) {
            Ok(meta) => meta,
            Err(e) => {
                outcome.failed.push((src.clone(), format!("Không đọc được thông tin nguồn: {e}")));
                continue;
            }
        };
        if is_link(&meta) {
            continue;
        }

        if meta.is_dir() {
            if is_copy_into_self(src, dest, dest_canon.as_deref()) {
                outcome.failed.push((
                    src.clone(),
                    "Không thể chép thư mục vào chính nó hoặc thư mục con của nó.".into(),
                ));
                continue;
            }
            let Some(name) = src.file_name() else {
                outcome.failed.push((src.clone(), "Đường dẫn nguồn không có tên thư mục.".into()));
                continue;
            };
            let target_dir = match create_top_level(dest, name, true, std::fs::create_dir) {
                Ok((dir, ())) => dir,
                Err(e) => {
                    outcome.failed.push((src.clone(), format!("Không tạo được thư mục đích: {e}")));
                    continue;
                }
            };
            outcome.created.push(target_dir.clone());
            if copy_dir_contents(src, &target_dir, control, &mut buf, &mut outcome.failed, &is_cloud) {
                outcome.cancelled = true;
                break;
            }
            if let Ok(mtime) = meta.modified() {
                set_dir_modified(&target_dir, mtime);
            }
        } else {
            let Some(name) = src.file_name() else {
                outcome.failed.push((src.clone(), "Đường dẫn nguồn không có tên file.".into()));
                continue;
            };
            let create = || create_top_level(dest, name, false, File::create_new);
            match copy_file(src, &meta, create, control, &mut buf, &is_cloud) {
                CopyResult::Copied(target) => outcome.created.push(target),
                CopyResult::Cancelled => {
                    outcome.cancelled = true;
                    break;
                }
                CopyResult::Failed(reason) => outcome.failed.push((src.clone(), reason)),
            }
        }
    }

    outcome
}

/// Sleep in 100 ms steps while paused; always prioritize checking cancel. Returns `true` if
/// canceled.
fn wait_or_cancelled(control: &Control) -> bool {
    loop {
        if control.cancelled.load(Ordering::Acquire) {
            return true;
        }
        if !control.paused.load(Ordering::Acquire) {
            return false;
        }
        std::thread::sleep(PAUSE_STEP);
    }
}

/// Precompute total size of files to copy. `None` if canceled mid-scan.
fn compute_total_bytes(
    sources: &[PathBuf],
    dest: &Path,
    dest_canon: Option<&Path>,
    control: &Control,
    is_cloud: &dyn Fn(&Path, u32) -> bool,
) -> Option<u64> {
    let mut total = 0u64;
    let mut pending = Vec::new();
    for src in sources {
        if control.cancelled.load(Ordering::Acquire) {
            return None;
        }
        let Ok(meta) = std::fs::symlink_metadata(exact(src)) else { continue };
        if is_link(&meta) {
            continue;
        }
        if meta.is_dir() {
            if src.file_name().is_none() || is_copy_into_self(src, dest, dest_canon) {
                continue;
            }
            pending.push(src.clone());
        } else if !is_cloud(src, meta.file_attributes()) {
            total = total.saturating_add(meta.len());
        }
    }

    while let Some(dir) = pending.pop() {
        if control.cancelled.load(Ordering::Acquire) {
            return None;
        }
        let Ok(entries) = std::fs::read_dir(exact(&dir)) else { continue };
        for entry in entries.flatten() {
            if control.cancelled.load(Ordering::Acquire) {
                return None;
            }
            let path = dir.join(entry.file_name());
            let Ok(meta) = std::fs::symlink_metadata(exact(&path)) else { continue };
            if is_link(&meta) {
                continue;
            }
            if meta.is_dir() {
                pending.push(path);
            } else if !is_cloud(&path, meta.file_attributes()) {
                total = total.saturating_add(meta.len());
            }
        }
    }

    Some(total)
}

/// Check whether `dest` is `src` or lies inside `src`.
fn is_copy_into_self(src: &Path, dest: &Path, dest_canon: Option<&Path>) -> bool {
    if let (Ok(src_real), Some(dest_real)) = (std::fs::canonicalize(exact(src)), dest_canon) {
        return is_same_or_inside(&src_real, dest_real);
    }
    let src_norm = normalize(&plain(src));
    let dest_norm = normalize(&plain(dest));
    is_same_or_inside(&src_norm, &dest_norm)
}

/// Whether `dest` equals `src` or is a subfolder of `src` by path components.
fn is_same_or_inside(src: &Path, dest: &Path) -> bool {
    let mut src_parts = src.components();
    let mut dest_parts = dest.components();
    loop {
        match (src_parts.next(), dest_parts.next()) {
            (None, _) => return true,
            (Some(_), None) => return false,
            (Some(a), Some(b)) => {
                let a_wide: Vec<u16> = a.as_os_str().encode_wide().collect();
                let b_wide: Vec<u16> = b.as_os_str().encode_wide().collect();
                if !same_name_ignoring_case(&a_wide, &b_wide) {
                    return false;
                }
            }
        }
    }
}

/// Create a top-level entry in `dest`. Retry with another name if someone raced and took it.
fn create_top_level<T>(
    dest: &Path,
    name: &OsStr,
    is_dir: bool,
    create: impl Fn(PathBuf) -> io::Result<T>,
) -> io::Result<(PathBuf, T)> {
    for _ in 0..MAX_NAME_RETRIES {
        let target = pick_top_level_target(dest, name, is_dir);
        match create(exact(&target)) {
            Ok(made) => return Ok((target, made)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    let what = if is_dir { "thư mục" } else { "file" };
    Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("Không tìm được tên {what} trống trong thư mục đích.")))
}

/// Pick a top-level destination path in `dest`; use `free_name` if the name already exists.
fn pick_top_level_target(dest: &Path, name: &OsStr, is_dir: bool) -> PathBuf {
    let direct = dest.join(name);
    if matches!(
        std::fs::symlink_metadata(exact(&direct)),
        Err(e) if e.kind() == io::ErrorKind::NotFound
    ) {
        return direct;
    }
    let path = Path::new(name);
    let (base, ext) = match path.extension().filter(|_| !is_dir) {
        Some(ext) => (
            path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            format!(".{}", ext.to_string_lossy()),
        ),
        None => (name.to_string_lossy().into_owned(), String::new()),
    };
    dest.join(free_name(dest, &base, &ext))
}

enum CopyResult {
    Copied(PathBuf),
    Cancelled,
    Failed(String),
}

/// Copy one file into the target opened by `create`.
fn copy_file(
    src: &Path,
    meta: &Metadata,
    create: impl FnOnce() -> io::Result<(PathBuf, File)>,
    control: &Control,
    buf: &mut [u8],
    is_cloud: &dyn Fn(&Path, u32) -> bool,
) -> CopyResult {
    if is_cloud(src, meta.file_attributes()) {
        return CopyResult::Failed("File chỉ có trên mây, bỏ qua để không tự tải về.".into());
    }
    let mut reader = match File::open(exact(src)) {
        Ok(file) => file,
        Err(e) => return CopyResult::Failed(format!("Không mở được file nguồn: {e}")),
    };
    let modified = reader.metadata().ok().and_then(|m| m.modified().ok()).or_else(|| meta.modified().ok());
    match create() {
        Ok((target, writer)) => copy_stream(&mut reader, writer, target, modified, control, buf),
        Err(e) => CopyResult::Failed(format!("Không tạo được file đích: {e}")),
    }
}

/// Copy in 1 MiB chunks, remove the partial file on cancel or error, then restore modification
/// time.
fn copy_stream(
    reader: &mut File,
    mut writer: File,
    dst: PathBuf,
    modified: Option<SystemTime>,
    control: &Control,
    buf: &mut [u8],
) -> CopyResult {
    loop {
        if wait_or_cancelled(control) {
            drop(writer);
            let _ = std::fs::remove_file(exact(&dst));
            return CopyResult::Cancelled;
        }
        let read = match reader.read(buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => {
                drop(writer);
                let _ = std::fs::remove_file(exact(&dst));
                return CopyResult::Failed(format!("Không đọc được file nguồn: {e}"));
            }
        };
        if let Err(e) = writer.write_all(&buf[..read]) {
            drop(writer);
            let _ = std::fs::remove_file(exact(&dst));
            return CopyResult::Failed(format!("Không ghi được file đích: {e}"));
        }
        control.done_bytes.fetch_add(read as u64, Ordering::Relaxed);
    }
    if let Some(mtime) = modified {
        // File is still usable if the drive rejects setting timestamps.
        let _ = writer.set_modified(mtime);
    }
    CopyResult::Copied(dst)
}

/// Recursively copy all contents of `src_dir` into `dst_dir`. Returns `true` if canceled.
fn copy_dir_contents(
    src_dir: &Path,
    dst_dir: &Path,
    control: &Control,
    buf: &mut [u8],
    failed: &mut Vec<(PathBuf, String)>,
    is_cloud: &dyn Fn(&Path, u32) -> bool,
) -> bool {
    let entries = match std::fs::read_dir(exact(src_dir)) {
        Ok(entries) => entries,
        Err(e) => {
            failed.push((src_dir.to_path_buf(), format!("Không đọc được thư mục nguồn: {e}")));
            return false;
        }
    };

    let mut names = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => names.push(entry.file_name()),
            Err(e) => failed.push((src_dir.to_path_buf(), format!("Không đọc được mục con: {e}"))),
        }
    }
    names.sort();

    for name in names {
        if wait_or_cancelled(control) {
            return true;
        }
        let child_src = src_dir.join(&name);
        let child_dst = dst_dir.join(&name);

        let meta = match std::fs::symlink_metadata(exact(&child_src)) {
            Ok(meta) => meta,
            Err(e) => {
                failed.push((child_src, format!("Không đọc được thông tin mục: {e}")));
                continue;
            }
        };
        if is_link(&meta) {
            continue;
        }

        if meta.is_dir() {
            if let Err(e) = std::fs::create_dir(exact(&child_dst)) {
                failed.push((child_src, format!("Không tạo được thư mục đích: {e}")));
                continue;
            }
            if copy_dir_contents(&child_src, &child_dst, control, buf, failed, is_cloud) {
                return true;
            }
            if let Ok(mtime) = meta.modified() {
                set_dir_modified(&child_dst, mtime);
            }
        } else {
            let create = || File::create_new(exact(&child_dst)).map(|file| (child_dst.clone(), file));
            match copy_file(&child_src, &meta, create, control, buf, is_cloud) {
                CopyResult::Copied(_) => {}
                CopyResult::Cancelled => return true,
                CopyResult::Failed(reason) => failed.push((child_src, reason)),
            }
        }
    }

    false
}

/// Restore modification time on the destination folder; ignore if the filesystem does not support
/// it.
fn set_dir_modified(dir: &Path, mtime: SystemTime) {
    if let Ok(handle) = OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(exact(dir))
    {
        let _ = handle.set_modified(mtime);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nhan_dien_thu_muc_con_khong_phan_biet_hoa_thuong() {
        assert!(is_same_or_inside(Path::new(r"C:\Temp\A"), Path::new(r"c:\temp\a")));
        assert!(is_same_or_inside(Path::new(r"C:\Temp\A"), Path::new(r"C:\temp\a\con\sau")));
        assert!(!is_same_or_inside(Path::new(r"C:\Temp\A"), Path::new(r"C:\Temp\AB")));
        assert!(!is_same_or_inside(Path::new(r"C:\Temp\A\Con"), Path::new(r"C:\Temp\A")));
    }

    #[test]
    fn bo_qua_file_chi_co_tren_may_va_bao_loi() {
        let nguon = tempfile::tempdir().unwrap();
        let dich = tempfile::tempdir().unwrap();

        let file_may = nguon.path().join("tren_may.cloud");
        std::fs::write(&file_may, b"khong duoc tai").unwrap();

        let thu_muc = nguon.path().join("du_an");
        std::fs::create_dir(&thu_muc).unwrap();
        let file_thuong = thu_muc.join("thuong.txt");
        let file_may_con = thu_muc.join("anh.cloud");
        std::fs::write(&file_thuong, b"du lieu cuc bo").unwrap();
        std::fs::write(&file_may_con, b"file may trong thu muc").unwrap();

        let control = Control::default();
        let outcome = copy_with(
            &[file_may.clone(), thu_muc.clone()],
            dich.path(),
            &control,
            |path, attrs| {
                is_cloud_only(attrs)
                    || path.extension().is_some_and(|e| e.eq_ignore_ascii_case("cloud"))
            },
        );

        assert!(!outcome.cancelled);
        assert_eq!(outcome.created, vec![dich.path().join("du_an")]);
        assert!(!dich.path().join("tren_may.cloud").exists());
        assert!(!dich.path().join("du_an").join("anh.cloud").exists());
        assert_eq!(
            std::fs::read(dich.path().join("du_an").join("thuong.txt")).unwrap(),
            b"du lieu cuc bo"
        );
        assert_eq!(control.total_bytes.load(Ordering::Relaxed), b"du lieu cuc bo".len() as u64);
        assert_eq!(control.done_bytes.load(Ordering::Relaxed), b"du lieu cuc bo".len() as u64);

        let loi: Vec<PathBuf> = outcome.failed.iter().map(|(p, _)| p.clone()).collect();
        assert_eq!(loi, vec![file_may, file_may_con]);
    }
}
