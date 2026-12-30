//! ZIP files: list like a folder, extract, and compress.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::clock::unix_ms;
use crate::error::{ErrorCode, SfeError};
use crate::fileop::free_name;
use crate::path::exact;
use crate::process::background;
use crate::win::{local_midnight_ms, local_parts};

/// An item directly inside a folder of a ZIP file.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    pub folder: bool,
    pub size: u64,
    pub modified_ms: i64,
}

/// Progress of a compress or extract operation, along with its Cancel flag.
#[derive(Default)]
pub struct Job {
    done: AtomicU64,
    total: AtomicU64,
    stop: AtomicBool,
}

impl Job {
    pub fn done(&self) -> u64 {
        self.done.load(Ordering::Relaxed)
    }
    /// 0 when unknown in advance.
    pub fn total(&self) -> u64 {
        self.total.load(Ordering::Relaxed)
    }
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
    fn check(&self) -> Result<(), SfeError> {
        match self.stop.load(Ordering::Relaxed) {
            true => Err(SfeError::new(ErrorCode::Cancelled, "Đã hủy.")),
            false => Ok(()),
        }
    }
    /// Copy in chunks so progress can be tracked and cancellation can happen mid-stream.
    fn copy(&self, from: &mut (impl Read + ?Sized), to: &mut impl Write) -> Result<(), SfeError> {
        let mut block = vec![0; 64 * 1024];
        loop {
            self.check()?;
            let read = from.read(&mut block).map_err(io)?;
            if read == 0 {
                return Ok(());
            }
            to.write_all(&block[..read]).map_err(io)?;
            self.done.fetch_add(read as u64, Ordering::Relaxed);
        }
    }
}

fn unreadable(e: zip::result::ZipError) -> SfeError {
    use zip::result::ZipError;
    match e {
        ZipError::InvalidPassword => SfeError::new(ErrorCode::Password, "Sai mật khẩu."),
        ZipError::UnsupportedArchive(why) if why == ZipError::PASSWORD_REQUIRED => {
            SfeError::new(ErrorCode::Password, "File ZIP này có mật khẩu.")
        }
        ZipError::UnsupportedArchive(why) => SfeError::new(ErrorCode::Unsupported, format!("Không đọc được file ZIP: {why}")),
        other => broken(other),
    }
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

/// Split `C:\a.zip\con` into the ZIP file and the inner path (joined by `/`). `None` if the path
/// does not enter a ZIP file.
pub fn split(path: &Path) -> Option<(PathBuf, String)> {
    let archive = path.ancestors().find(|p| is_zip(p) && exact(p).is_file())?;
    let inner = path.strip_prefix(archive).ok()?;
    let parts: Vec<String> = inner.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    Some((archive.to_path_buf(), parts.join("/")))
}

/// The ZIP central directory is read in tiny multi-byte chunks, so buffering is required.
fn open(archive: &Path) -> Result<ZipArchive<BufReader<File>>, SfeError> {
    ZipArchive::new(BufReader::new(File::open(exact(archive)).map_err(io)?)).map_err(broken)
}

/// Path components of a ZIP entry name; `None` if the name escapes the extraction folder.
fn parts(name: &str) -> Option<Vec<&str>> {
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".").collect();
    let safe = |p: &&str| *p != ".." && !p.contains(':') && crate::fileop::check_name(p).is_ok();
    (!parts.is_empty() && parts.iter().all(safe)).then_some(parts)
}

/// ZIP stores local machine time without a timezone.
fn modified_ms(time: Option<zip::DateTime>) -> i64 {
    time.and_then(|t| {
        let midnight = local_midnight_ms(i32::from(t.year()), u32::from(t.month()), u32::from(t.day()))?;
        Some(midnight + (i64::from(t.hour()) * 3600 + i64::from(t.minute()) * 60 + i64::from(t.second())) * 1000)
    })
    .unwrap_or(0)
}

/// File modification time in ZIP format; falls back to default outside 1980–2107.
fn stamped(options: SimpleFileOptions, meta: &std::fs::Metadata) -> SimpleFileOptions {
    use std::os::windows::fs::MetadataExt;
    let [year, month, day, hour, minute, second] = local_parts(unix_ms(meta.last_write_time()));
    let part = |n: u16| n as u8;
    zip::DateTime::from_date_and_time(year, part(month), part(day), part(hour), part(minute), part(second))
        .map_or(options, |time| options.last_modified_time(time))
}

/// Direct children of `inner`. Folders without explicit entries in the ZIP still appear.
pub fn list(archive: &Path, inner: &str) -> Result<Vec<Item>, SfeError> {
    let zip = open(archive)?;
    let under: Vec<&str> = inner.split('/').filter(|p| !p.is_empty()).collect();
    let mut found: BTreeMap<String, Item> = BTreeMap::new();
    let mut exists = under.is_empty();
    for i in 0..zip.len() {
        // Inspect only the central directory; do not read each entry's local header.
        let entry = zip.by_index_data(i).map_err(broken)?;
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

/// Windows alternate data stream recording a file's origin; opening a marked file shows a warning.
fn zone_stream(path: &Path) -> PathBuf {
    let mut stream = exact(path).into_os_string();
    stream.push(":Zone.Identifier");
    stream.into()
}

/// Extract into existing `dest`. Empty `only` extracts everything; otherwise extracts selected
/// items from `inner`. Never overwrites: collisions get new names. Returns new top-level items in
/// `dest`.
pub fn extract(archive: &Path, inner: &str, only: &[String], dest: &Path) -> Result<Vec<PathBuf>, SfeError> {
    extract_with(archive, inner, only, dest, None, &Job::default())
}

/// Like `extract`, with password, progress, and cancellation support.
pub fn extract_with(
    archive: &Path,
    inner: &str,
    only: &[String],
    dest: &Path,
    password: Option<&str>,
    job: &Job,
) -> Result<Vec<PathBuf>, SfeError> {
    let mut zip = open(archive)?;
    // If the ZIP was downloaded from the network, everything extracted from it inherits that mark.
    let zone = std::fs::read(zone_stream(archive)).ok();
    let under: Vec<&str> = inner.split('/').filter(|p| !p.is_empty()).collect();
    // Name at destination root -> actual name to write.
    let mut roots: BTreeMap<String, PathBuf> = BTreeMap::new();
    // Whether an item is selected depends only on its name, before opening its content.
    let wanted = |name: &str| {
        parts(name).is_some_and(|parts| {
            parts.len() > under.len() && parts[..under.len()] == under[..] && (only.is_empty() || only.iter().any(|n| n == parts[under.len()]))
        })
    };
    let mut chosen = Vec::new();
    for i in 0..zip.len() {
        let entry = zip.by_index_data(i).map_err(broken)?;
        if entry.name().is_ok_and(|name| wanted(&name)) {
            job.total.fetch_add(entry.size(), Ordering::Relaxed);
            chosen.push(i);
        }
    }
    for i in chosen {
        job.check()?;
        let mut entry = match password {
            Some(password) => zip.by_index_decrypt(i, password.as_bytes()),
            None => zip.by_index(i),
        }
        .map_err(unreadable)?;
        let Ok(name) = entry.name().map(|n| n.into_owned()) else { continue };
        let Some(parts) = parts(&name) else { continue };
        let rest = &parts[under.len()..];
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
        if let Err(e) = job.copy(&mut entry, &mut out) {
            drop(out);
            let _ = std::fs::remove_file(exact(&target));
            return Err(e);
        }
        if let Some(zone) = &zone {
            // FAT and exFAT drives do not support alternate data streams: extraction still succeeds without
            // the mark.
            let _ = std::fs::write(zone_stream(&target), zone);
        }
        // Set timestamps last: writing an alternate data stream also updates modification time.
        if time > 0 {
            // File is still usable if the drive rejects setting timestamps.
            let _ = out.set_modified(UNIX_EPOCH + Duration::from_millis(time as u64));
        }
    }
    Ok(roots.into_values().collect())
}

/// Compress items into a new ZIP file `out`. Links (junctions, symlinks) are not followed.
pub fn compress(paths: &[PathBuf], out: &Path) -> Result<(), SfeError> {
    compress_with(paths, out, &Job::default())
}

/// Like `compress`, with progress and cancellation support.
pub fn compress_with(paths: &[PathBuf], out: &Path, job: &Job) -> Result<(), SfeError> {
    let file = File::create_new(exact(out)).map_err(io)?;
    let done = write(paths, file, job);
    if done.is_err() {
        let _ = std::fs::remove_file(exact(out));
    }
    done
}

fn unzippable(e: zip::result::ZipError) -> SfeError {
    SfeError::new(ErrorCode::Io, format!("Không nén được: {e}"))
}

fn write(paths: &[PathBuf], out: File, job: &Job) -> Result<(), SfeError> {
    let mut zip = ZipWriter::new(out);
    let items = paths.iter().filter_map(|p| Some((p.clone(), p.file_name()?.to_string_lossy().into_owned()))).collect();
    fill(&mut zip, items, job)?;
    zip.finish().map_err(unzippable)?;
    Ok(())
}

/// Total bytes to read, for the progress bar. Does not follow links.
fn weigh(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(exact(path)) else { return 0 };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() || crate::attributes::is_link(&meta) {
        return 0;
    }
    let Ok(inside) = std::fs::read_dir(exact(path)) else { return 0 };
    inside.filter_map(Result::ok).map(|e| weigh(&path.join(e.file_name()))).sum()
}

/// Write each item (path, name in ZIP) and everything beneath it.
fn fill(zip: &mut ZipWriter<File>, mut pending: Vec<(PathBuf, String)>, job: &Job) -> Result<(), SfeError> {
    let failed = unzippable;
    let options = SimpleFileOptions::default().large_file(true);
    job.total.fetch_add(pending.iter().map(|(p, _)| weigh(p)).sum(), Ordering::Relaxed);
    pending.reverse();
    while let Some((path, name)) = pending.pop() {
        job.check()?;
        let meta = std::fs::symlink_metadata(exact(&path)).map_err(io)?;
        if crate::attributes::is_link(&meta) {
            continue;
        }
        if meta.is_dir() {
            zip.add_directory(format!("{name}/"), stamped(options, &meta)).map_err(failed)?;
            let mut inside: Vec<_> = std::fs::read_dir(exact(&path)).map_err(io)?.collect::<Result<_, _>>().map_err(io)?;
            inside.sort_by_key(|e| std::cmp::Reverse(e.file_name()));
            pending.extend(inside.into_iter().map(|e| (path.join(e.file_name()), format!("{name}/{}", e.file_name().to_string_lossy()))));
        } else {
            zip.start_file(name, stamped(options, &meta)).map_err(failed)?;
            job.copy(&mut File::open(exact(&path)).map_err(io)?, zip)?;
        }
    }
    Ok(())
}

/// Add files and folders into folder `inner` of an existing ZIP; collisions get new names. Works
/// on a temporary copy before replacing, so errors or cancellation leave the original intact.
pub fn add(archive: &Path, inner: &str, paths: &[PathBuf], job: &Job) -> Result<(), SfeError> {
    let target = exact(archive);
    let same = |p: &PathBuf| p.as_os_str().to_string_lossy().eq_ignore_ascii_case(&archive.as_os_str().to_string_lossy());
    if paths.iter().any(same) {
        return Err(SfeError::new(ErrorCode::Invalid, "Không thêm file ZIP vào chính nó."));
    }
    let under: Vec<&str> = inner.split('/').filter(|p| !p.is_empty()).collect();
    let mut taken: Vec<String> = list(archive, inner)?.into_iter().map(|i| i.name.to_lowercase()).collect();
    let items = paths
        .iter()
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            let file = Path::new(&name);
            let (stem, ext) = match file.extension().filter(|_| !path.is_dir()) {
                Some(ext) => (file.file_stem().unwrap_or_default().to_string_lossy().into_owned(), format!(".{}", ext.to_string_lossy())),
                None => (name.clone(), String::new()),
            };
            let mut free = name.clone();
            let mut n = 1;
            while taken.contains(&free.to_lowercase()) {
                n += 1;
                free = format!("{stem} ({n}){ext}");
            }
            taken.push(free.to_lowercase());
            let inside = under.iter().copied().chain([free.as_str()]).collect::<Vec<_>>().join("/");
            Some((path.clone(), inside))
        })
        .collect();

    let mut draft = archive.as_os_str().to_owned();
    draft.push(".sfe-tmp");
    let draft = exact(Path::new(&draft));
    let done = (|| {
        std::fs::copy(&target, &draft).map_err(io)?;
        let file = File::options().read(true).write(true).open(&draft).map_err(io)?;
        let mut zip = ZipWriter::new_append(file).map_err(unzippable)?;
        fill(&mut zip, items, job)?;
        zip.finish().map_err(unzippable)?;
        std::fs::rename(&draft, &target).map_err(io)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&draft);
    }
    done
}

/// Remove `names` from folder `inner`, including everything inside them. Works on a temporary copy
/// before replacing.
pub fn remove(archive: &Path, inner: &str, names: &[String]) -> Result<(), SfeError> {
    let under: Vec<&str> = inner.split('/').filter(|p| !p.is_empty()).collect();
    let gone = |name: &str| {
        parts(name).is_some_and(|parts| {
            parts.len() > under.len() && parts[..under.len()] == under[..] && names.iter().any(|n| n == parts[under.len()])
        })
    };
    let mut draft = archive.as_os_str().to_owned();
    draft.push(".sfe-tmp");
    let draft = exact(Path::new(&draft));
    let done = (|| {
        let mut from = open(archive)?;
        let mut to = ZipWriter::new(File::create_new(&draft).map_err(io)?);
        to.set_raw_comment(from.comment().into()).map_err(unzippable)?;
        for i in 0..from.len() {
            // Copy raw compressed data directly: no decompression, and password-protected entries stay
            // protected.
            let entry = from.by_index_raw(i).map_err(broken)?;
            if entry.name().is_ok_and(|name| gone(&name)) {
                continue;
            }
            to.raw_copy_file(entry).map_err(unzippable)?;
        }
        to.finish().map_err(unzippable)?;
        drop(from);
        std::fs::rename(&draft, exact(archive)).map_err(io)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&draft);
    }
    done
}

/// Archive formats the app cannot read directly but Windows `tar.exe` can.
pub fn is_other_archive(path: &Path) -> bool {
    const KINDS: [&str; 8] = ["rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst"];
    path.extension().is_some_and(|e| KINDS.iter().any(|k| e.eq_ignore_ascii_case(k)))
}

/// Extract an entire non-ZIP archive into `dest` (a new, empty folder). Uses `tar.exe`
/// (libarchive) first; password-protected 7z uses the app's library, RAR uses 7-Zip or WinRAR.
pub fn extract_other(archive: &Path, dest: &Path, password: Option<&str>, job: &Job) -> Result<(), SfeError> {
    let kind = archive.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    if let Err(e) = tar(archive, dest, job) {
        if e.code == ErrorCode::Cancelled || !matches!(kind.as_str(), "7z" | "rar") {
            return Err(e);
        }
        empty(dest)?;
        match kind.as_str() {
            "7z" => seven(archive, dest, password, job)?,
            _ => rar(archive, dest, password, job)?,
        }
    }
    if let Ok(zone) = std::fs::read(zone_stream(archive)) {
        mark(dest, &zone);
    }
    Ok(())
}

/// Clean up leftovers from a failed extraction.
fn empty(dest: &Path) -> Result<(), SfeError> {
    for entry in std::fs::read_dir(exact(dest)).map_err(io)?.filter_map(Result::ok) {
        let path = exact(&dest.join(entry.file_name()));
        match entry.file_type().map_err(io)?.is_dir() {
            true => std::fs::remove_dir_all(path),
            false => std::fs::remove_file(path),
        }
        .map_err(io)?;
    }
    Ok(())
}

fn tar(archive: &Path, dest: &Path, job: &Job) -> Result<(), SfeError> {
    let windows = std::env::var_os("SystemRoot").ok_or_else(|| broken("không tìm thấy Windows"))?;
    let mut command = background(Path::new(&windows).join(r"System32\tar.exe"));
    command.arg("-xf").arg(archive).arg("-C").arg(dest);
    match run(command, None, job)? {
        Some(0) => Ok(()),
        _ => Err(broken("Windows không giải nén được file này")),
    }
}

/// Run an extraction program, feed `input` to stdin, and support cancellation. Returns exit code.
fn run(mut command: std::process::Command, input: Option<&str>, job: &Job) -> Result<Option<i32>, SfeError> {
    use std::process::Stdio;
    command.stdout(Stdio::null()).stderr(Stdio::null());
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command.spawn().map_err(io)?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        // If the program exits before reading stdin, its exit code explains why.
        let _ = stdin.write_all(format!("{input}\r\n").as_bytes());
    }
    loop {
        if let Err(e) = job.check() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        match child.try_wait().map_err(io)? {
            Some(status) => return Ok(status.code()),
            None => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

fn locked(wrong: bool) -> SfeError {
    SfeError::new(ErrorCode::Password, if wrong { "Sai mật khẩu." } else { "File nén này có mật khẩu." })
}

fn seven(archive: &Path, dest: &Path, password: Option<&str>, job: &Job) -> Result<(), SfeError> {
    use sevenz_rust2::{ArchiveReader, Error, Password};
    let failed = |e: Error| match e {
        Error::PasswordRequired => locked(false),
        Error::MaybeBadPassword(_) => locked(true),
        Error::ChecksumVerificationFailed if password.is_some() => locked(true),
        other => broken(format!("{other}")),
    };
    let key = password.map_or_else(Password::empty, Password::from);
    let file = File::open(exact(archive)).map_err(io)?;
    let mut reader = ArchiveReader::new(file, key).map_err(failed)?;
    let mut stopped = None;
    reader
        .for_each_entries(|entry, content| {
            let Some(parts) = parts(&entry.name) else { return std::io::copy(content, &mut std::io::sink()).map(|_| true).map_err(Error::from) };
            let target = parts.iter().fold(dest.to_path_buf(), |path, part| path.join(part));
            let written = (|| {
                if entry.is_directory {
                    return std::fs::create_dir_all(exact(&target)).map_err(io);
                }
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(exact(parent)).map_err(io)?;
                }
                job.copy(content, &mut File::create_new(exact(&target)).map_err(io)?)
            })();
            match written {
                Ok(()) => Ok(true),
                Err(e) => {
                    stopped = Some(e);
                    Ok(false)
                }
            }
        })
        .map_err(failed)?;
    // Read errors with a password are usually a wrong password, not a disk error.
    match stopped {
        Some(e) if e.code == ErrorCode::Cancelled => Err(e),
        Some(_) if password.is_some() => Err(locked(true)),
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// WinRAR's `UnRAR.exe` or 7-Zip's `7z.exe`.
fn rar_tool() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(std::env::var_os)
        .flat_map(|root| [r"WinRAR\UnRAR.exe", r"7-Zip\7z.exe"].map(|tool| Path::new(&root).join(tool)))
        .find(|tool| tool.is_file())
}

fn rar(archive: &Path, dest: &Path, password: Option<&str>, job: &Job) -> Result<(), SfeError> {
    let tool = rar_tool().ok_or_else(|| {
        SfeError::new(ErrorCode::Unsupported, "Không đọc được file RAR này. Nếu file có mật khẩu, cần cài 7-Zip hoặc WinRAR.")
    })?;
    let unrar = tool.file_name().is_some_and(|n| n.eq_ignore_ascii_case("UnRAR.exe"));
    let mut command = background(tool);
    // Pass the password via stdin, never on the command line.
    if unrar {
        let mut to = dest.as_os_str().to_owned();
        to.push("\\");
        command.args(["x", "-idq", "-y"]);
        if password.is_none() {
            command.arg("-p-");
        }
        command.arg("--").arg(archive).arg(to);
    } else {
        let mut to = std::ffi::OsString::from("-o");
        to.push(dest);
        command.args(["x", "-y"]).arg(to).arg("--").arg(archive);
    }
    match run(command, Some(password.unwrap_or("")), job)? {
        Some(0) => Ok(()),
        // 11 and 255 are UnRAR's wrong-password exit codes; 7-Zip returns 2.
        Some(2 | 3 | 11 | 255) => Err(locked(password.is_some())),
        _ => Err(broken("không giải nén được file RAR")),
    }
}

/// Mark every file in `dir` as "downloaded from the Internet".
fn mark(dir: &Path, zone: &[u8]) {
    let Ok(inside) = std::fs::read_dir(exact(dir)) else { return };
    for entry in inside.filter_map(Result::ok) {
        let path = dir.join(entry.file_name());
        let Ok(meta) = std::fs::symlink_metadata(exact(&path)) else { continue };
        if crate::attributes::is_link(&meta) {
            continue;
        }
        if meta.is_dir() {
            mark(&path, zone);
            continue;
        }
        let when = meta.modified().ok();
        if std::fs::write(zone_stream(&path), zone).is_ok()
            && let Some(when) = when
            && let Ok(file) = File::options().write(true).open(exact(&path))
        {
            let _ = file.set_modified(when);
        }
    }
}
