//! Remember where file types are frequently moved to suggest destinations.

use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::path::{key, long, same_place};
use crate::places;
use crate::sync::lock;

/// Beyond this count, drop the least recently used pair.
const KEPT: usize = 500;
const SHOWN: usize = 3;
/// After this period, a move counts for half as much.
const HALF_MS: f64 = 30.0 * 86_400_000.0;
/// This many batches establish a habit; a batch may contain multiple files.
const HABIT_TIMES: u32 = 3;
const HABIT_AGE_MS: i64 = 90 * 86_400_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Learned {
    ext: String,
    folder: String,
    count: u32,
    last_ms: i64,
    /// Previous folder of the file. Empty if recorded by an older version or from a network drive.
    #[serde(default)]
    from: String,
    /// Number of move batches.
    #[serde(default)]
    times: u32,
    /// User dismissed rule suggestions for this pattern.
    #[serde(default)]
    declined: bool,
}

/// File type frequently moved from one folder to the same destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Habit {
    /// File extensions, lowercase, without a leading dot.
    pub exts: Vec<String>,
    pub dest: String,
    pub files: u32,
    pub times: u32,
}

static SAVING: Mutex<()> = Mutex::new(());

fn file_of(data: &Path) -> PathBuf {
    data.join("moves.json")
}

/// `None`: the file exists but cannot be read (locked), so do not overwrite history.
fn read(data: &Path) -> Option<Vec<Learned>> {
    match std::fs::read(file_of(data)) {
        Ok(bytes) => Some(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Vec::new()),
        Err(_) => None,
    }
}

fn write(data: &Path, all: &[Learned]) {
    let temp = data.join(format!("moves.{}.tmp", std::process::id()));
    // Failing to write only means one fewer suggestion next time.
    let _ = std::fs::create_dir_all(data);
    if serde_json::to_vec(all).ok().and_then(|bytes| std::fs::write(&temp, bytes).ok()).is_some() {
        let _ = std::fs::rename(&temp, file_of(data));
    }
}

/// Network drives, including mapped drive letters, are neither remembered nor queried: an
/// unreachable server would stall the menu.
fn local(folder: &Path) -> bool {
    matches!(folder.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) if places::is_local(letter)))
}

fn ext_of(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Expand short names like `PROGRA~1`: history stores long names, while the current folder may
/// use a short name.
fn full(path: &Path) -> PathBuf {
    long(path).unwrap_or_else(|| path.to_path_buf())
}

/// Record recently moved files as (old, new) path pairs. In-place renames do not count; network
/// drives are skipped because checking if they still exist can block.
pub fn record(data: &Path, moved: &[(PathBuf, PathBuf)], now_ms: i64) {
    let text = |p: &Path| p.to_string_lossy().into_owned();
    // Case-insensitive key, alongside display casing to persist and file count.
    let mut found: BTreeMap<(String, String, String), (String, String, u32)> = BTreeMap::new();
    for (from, to) in moved {
        let (Some(source), Some(folder)) = (from.parent(), to.parent()) else { continue };
        let ext = ext_of(from);
        // Files without an extension say nothing about their type.
        if ext.is_empty() || !local(folder) || same_place(source, folder) {
            continue;
        }
        let source = if local(source) { text(&full(source)) } else { String::new() };
        found.entry((ext, key(Path::new(&source)), key(folder))).or_insert_with(|| (source, text(folder), 0)).2 += 1;
    }
    // Without APPDATA, `data` is a relative path: do not write into the current working directory.
    if found.is_empty() || !data.is_absolute() {
        return;
    }
    let _saving = lock(&SAVING);
    let Some(mut all) = read(data) else { return };
    for ((ext, from_key, folder_key), (from, folder, files)) in found {
        match all.iter_mut().find(|l| l.ext == ext && key(Path::new(&l.folder)) == folder_key && key(Path::new(&l.from)) == from_key) {
            Some(known) => {
                known.count += files;
                known.times += 1;
                known.last_ms = now_ms;
            }
            None => all.push(Learned { ext, folder, count: files, last_ms: now_ms, from, times: 1, declined: false }),
        }
    }
    all.sort_by_key(|l| std::cmp::Reverse(l.last_ms));
    all.truncate(KEPT);
    write(data, &all);
}

/// Folders that frequently receive files of the same type as `files`, excluding `here`, limited to
/// folders that still exist.
pub fn suggest(data: &Path, files: &[PathBuf], here: &Path, now_ms: i64) -> Vec<PathBuf> {
    if !data.is_absolute() {
        return Vec::new();
    }
    let exts: HashSet<String> = files.iter().map(|f| ext_of(f)).filter(|e| !e.is_empty()).collect();
    let mut scores: Vec<(String, PathBuf, f64)> = Vec::new();
    for learned in read(data).unwrap_or_default().into_iter().filter(|l| exts.contains(&l.ext)) {
        let folder = PathBuf::from(&learned.folder);
        let score = f64::from(learned.count) / (1.0 + (now_ms - learned.last_ms).max(0) as f64 / HALF_MS);
        let id = key(&folder);
        match scores.iter_mut().find(|s| s.0 == id) {
            Some(known) => known.2 += score,
            None => scores.push((id, folder, score)),
        }
    }
    scores.sort_by(|a, b| b.2.total_cmp(&a.2));
    let here = full(here);
    scores.into_iter().map(|s| s.1).filter(|folder| local(folder) && folder.is_dir() && !same_place(&full(folder), &here)).take(SHOWN).collect()
}

/// Moves from `here` repeated enough to warrant a rule, most frequent first.
/// `covered`: extensions already handled by a rule.
pub fn habits(data: &Path, here: &Path, now_ms: i64, covered: impl Fn(&str) -> bool) -> Vec<Habit> {
    if !data.is_absolute() {
        return Vec::new();
    }
    let here = key(&full(here));
    let mine: Vec<Learned> = read(data).unwrap_or_default().into_iter().filter(|l| !l.from.is_empty() && key(Path::new(&l.from)) == here).collect();
    let mut found: Vec<Habit> = Vec::new();
    for learned in mine.iter().filter(|l| !l.declined && l.times >= HABIT_TIMES && now_ms - l.last_ms <= HABIT_AGE_MS) {
        // Rules split extensions on spaces and commas: `a.pdf cũ` would become a rule for all PDF files.
        if !learned.ext.chars().all(char::is_alphanumeric) || covered(&learned.ext) {
            continue;
        }
        // If the same type goes to many places, the extension does not indicate where it belongs.
        let all: u32 = mine.iter().filter(|l| l.ext == learned.ext).map(|l| l.count).sum();
        let folder = Path::new(&learned.folder);
        if u64::from(learned.count) * 4 < u64::from(all) * 3 || !local(folder) || !folder.is_dir() {
            continue;
        }
        match found.iter_mut().find(|h| same_place(Path::new(&h.dest), folder)) {
            Some(habit) => {
                habit.exts.push(learned.ext.clone());
                habit.files += learned.count;
                habit.times = habit.times.max(learned.times);
            }
            None => found.push(Habit { exts: vec![learned.ext.clone()], dest: learned.folder.clone(), files: learned.count, times: learned.times }),
        }
    }
    found.iter_mut().for_each(|h| h.exts.sort());
    found.sort_by_key(|h| std::cmp::Reverse((h.times, h.files)));
    found
}

/// Stop suggesting a rule for this pattern.
pub fn decline(data: &Path, here: &Path, dest: &Path, exts: &[String]) {
    if !data.is_absolute() {
        return;
    }
    let _saving = lock(&SAVING);
    let Some(mut all) = read(data) else { return };
    let here = full(here);
    for learned in all.iter_mut().filter(|l| exts.contains(&l.ext) && same_place(Path::new(&l.from), &here) && same_place(Path::new(&l.folder), dest)) {
        learned.declined = true;
    }
    write(data, &all);
}
