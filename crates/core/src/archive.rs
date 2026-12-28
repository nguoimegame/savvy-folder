//! File ZIP: liệt kê như một thư mục, giải nén và nén.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::error::{ErrorCode, SfeError};
use crate::fileop::free_name;
use crate::path::exact;
use crate::win::{ATTR_REPARSE_POINT, local_midnight_ms, local_parts, unix_ms};

/// Một mục ngay trong một thư mục của file ZIP.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    pub folder: bool,
    pub size: u64,
    pub modified_ms: i64,
}

fn broken(what: impl std::fmt::Display) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Không đọc được file ZIP: {what}"))
}

fn io(e: std::io::Error) -> SfeError {
    SfeError::from_io(&e)
}

fn is_zip(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

/// Tách `C:\a.zip\con` thành file ZIP và đường dẫn bên trong (nối bằng `/`). `None` nếu đường dẫn
/// không đi vào một file ZIP.
pub fn split(path: &Path) -> Option<(PathBuf, String)> {
    let archive = path.ancestors().find(|p| is_zip(p) && exact(p).is_file())?;
    let inner = path.strip_prefix(archive).ok()?;
    let parts: Vec<String> = inner.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    Some((archive.to_path_buf(), parts.join("/")))
}

fn open(archive: &Path) -> Result<ZipArchive<File>, SfeError> {
    ZipArchive::new(File::open(exact(archive)).map_err(io)?).map_err(broken)
}

/// Các phần của một tên trong ZIP; `None` khi tên đó thoát ra khỏi thư mục giải nén.
fn parts(name: &str) -> Option<Vec<&str>> {
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".").collect();
    let safe = |p: &&str| *p != ".." && !p.contains(':') && crate::fileop::check_name(p).is_ok();
    (!parts.is_empty() && parts.iter().all(safe)).then_some(parts)
}

/// ZIP ghi giờ máy, không kèm múi giờ.
fn modified_ms(time: Option<zip::DateTime>) -> i64 {
    time.and_then(|t| {
        let midnight = local_midnight_ms(i32::from(t.year()), u32::from(t.month()), u32::from(t.day()))?;
        Some(midnight + (i64::from(t.hour()) * 3600 + i64::from(t.minute()) * 60 + i64::from(t.second())) * 1000)
    })
    .unwrap_or(0)
}

/// Giờ sửa của một file theo dạng ZIP ghi; ngoài 1980–2107 thì để mặc định.
fn stamped(options: SimpleFileOptions, meta: &std::fs::Metadata) -> SimpleFileOptions {
    use std::os::windows::fs::MetadataExt;
    let [year, month, day, hour, minute, second] = local_parts(unix_ms(meta.last_write_time()));
    let part = |n: u16| n as u8;
    zip::DateTime::from_date_and_time(year, part(month), part(day), part(hour), part(minute), part(second))
        .map_or(options, |time| options.last_modified_time(time))
}

/// Các mục ngay trong `inner`. Thư mục không được ghi riêng trong ZIP vẫn hiện ra.
pub fn list(archive: &Path, inner: &str) -> Result<Vec<Item>, SfeError> {
    let mut zip = open(archive)?;
    let under: Vec<&str> = inner.split('/').filter(|p| !p.is_empty()).collect();
    let mut found: BTreeMap<String, Item> = BTreeMap::new();
    let mut exists = under.is_empty();
    for i in 0..zip.len() {
        let entry = zip.by_index_raw(i).map_err(broken)?;
        let Ok(name) = entry.name() else { continue };
        let Some(parts) = parts(&name) else { continue };
        if parts.len() <= under.len() || parts[..under.len()] != under[..] {
            exists |= parts == under && entry.is_dir();
            continue;
        }
        exists = true;
        let name = parts[under.len()];
        let folder = parts.len() > under.len() + 1 || entry.is_dir();
        let item = found.entry(name.to_string()).or_insert(Item { name: name.to_string(), folder, size: 0, modified_ms: 0 });
        if parts.len() == under.len() + 1 {
            item.size = if folder { 0 } else { entry.size() };
            item.modified_ms = modified_ms(entry.last_modified());
        }
    }
    if !exists {
        return Err(SfeError::new(ErrorCode::NotFound, "Không tìm thấy thư mục này trong file ZIP."));
    }
    Ok(found.into_values().collect())
}

/// Luồng phụ Windows dùng để nhớ file đến từ đâu; mở file có dấu này thì được cảnh báo.
fn zone_stream(path: &Path) -> PathBuf {
    let mut stream = exact(path).into_os_string();
    stream.push(":Zone.Identifier");
    stream.into()
}

/// Giải nén vào `dest` (đã có sẵn). `only` rỗng là tất cả; không thì là các mục của thư mục `inner`.
/// Không ghi đè: mục trùng tên được đặt tên mới. Trả về các mục mới nằm ngay trong `dest`.
pub fn extract(archive: &Path, inner: &str, only: &[String], dest: &Path) -> Result<Vec<PathBuf>, SfeError> {
    let mut zip = open(archive)?;
    // File ZIP tải từ mạng về thì những gì lấy ra từ nó cũng vậy.
    let zone = std::fs::read(zone_stream(archive)).ok();
    let under: Vec<&str> = inner.split('/').filter(|p| !p.is_empty()).collect();
    // Tên ở gốc đích -> tên thật sẽ ghi.
    let mut roots: BTreeMap<String, PathBuf> = BTreeMap::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(broken)?;
        let Ok(name) = entry.name().map(|n| n.into_owned()) else { continue };
        let Some(parts) = parts(&name) else { continue };
        if parts.len() <= under.len() || parts[..under.len()] != under[..] {
            continue;
        }
        let rest = &parts[under.len()..];
        if !only.is_empty() && !only.iter().any(|n| n == rest[0]) {
            continue;
        }
        let folder = rest.len() > 1 || entry.is_dir();
        let root = roots
            .entry(rest[0].to_string())
            .or_insert_with(|| {
                let path = Path::new(rest[0]);
                let (stem, ext) = match path.extension().filter(|_| !folder) {
                    Some(ext) => (path.file_stem().unwrap_or_default(), format!(".{}", ext.to_string_lossy())),
                    None => (path.as_os_str(), String::new()),
                };
                dest.join(free_name(dest, &stem.to_string_lossy(), &ext))
            })
            .clone();
        let target = rest[1..].iter().fold(root, |path, part| path.join(part));
        if entry.is_dir() {
            std::fs::create_dir_all(exact(&target)).map_err(io)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(exact(parent)).map_err(io)?;
        }
        let time = modified_ms(entry.last_modified());
        let mut out = File::create_new(exact(&target)).map_err(io)?;
        std::io::copy(&mut entry, &mut out).map_err(io)?;
        if let Some(zone) = &zone {
            // Đĩa FAT, exFAT không có luồng phụ: file vẫn giải nén được, chỉ không mang dấu.
            let _ = std::fs::write(zone_stream(&target), zone);
        }
        // Đặt giờ sau cùng: ghi luồng phụ cũng làm đổi giờ sửa.
        if time > 0 {
            // Đĩa không cho đặt giờ thì file vẫn dùng được.
            let _ = out.set_modified(UNIX_EPOCH + Duration::from_millis(time as u64));
        }
    }
    Ok(roots.into_values().collect())
}

/// Nén các mục vào file ZIP mới `out`. Liên kết (junction, symlink) không được đi theo.
pub fn compress(paths: &[PathBuf], out: &Path) -> Result<(), SfeError> {
    let file = File::create_new(exact(out)).map_err(io)?;
    let done = write(paths, file);
    if done.is_err() {
        let _ = std::fs::remove_file(exact(out));
    }
    done
}

fn write(paths: &[PathBuf], out: File) -> Result<(), SfeError> {
    use std::os::windows::fs::MetadataExt;
    let failed = |e: zip::result::ZipError| SfeError::new(ErrorCode::Io, format!("Không nén được: {e}"));
    let mut zip = ZipWriter::new(out);
    let options = SimpleFileOptions::default().large_file(true);
    let mut pending: Vec<(PathBuf, String)> = paths
        .iter()
        .filter_map(|p| Some((p.clone(), p.file_name()?.to_string_lossy().into_owned())))
        .collect();
    pending.reverse();
    while let Some((path, name)) = pending.pop() {
        let meta = std::fs::symlink_metadata(exact(&path)).map_err(io)?;
        if meta.file_attributes() & ATTR_REPARSE_POINT != 0 && meta.is_dir() || meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            zip.add_directory(format!("{name}/"), stamped(options, &meta)).map_err(failed)?;
            let mut inside: Vec<_> = std::fs::read_dir(exact(&path)).map_err(io)?.collect::<Result<_, _>>().map_err(io)?;
            inside.sort_by_key(|e| std::cmp::Reverse(e.file_name()));
            pending.extend(inside.into_iter().map(|e| (path.join(e.file_name()), format!("{name}/{}", e.file_name().to_string_lossy()))));
        } else {
            zip.start_file(name, stamped(options, &meta)).map_err(failed)?;
            std::io::copy(&mut File::open(exact(&path)).map_err(io)?, &mut zip).map_err(io)?;
        }
    }
    zip.finish().map_err(failed)?;
    Ok(())
}
