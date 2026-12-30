//! Junk left on disk by Windows and apps, removable without administrator privileges.
//!
//! Measuring and deleting share `sweep`, so reported sizes match what gets deleted. Deletion here
//! is permanent.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::attributes::is_link;
use crate::clock::{modified_ms, unix_ms};
use crate::path::exact;

/// Temp files newer than this may still be in use. Windows Disk Cleanup also uses 7 days.
pub const TEMP_KEEP_MS: i64 = 7 * 24 * 3600 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Junk {
    Temp,
    Thumbnails,
    Shaders,
    Internet,
    Reports,
    Chrome,
    Edge,
    Firefox,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    pub bytes: u64,
    pub files: u64,
    /// Files that could not be deleted, usually because an app has them open.
    pub left: u64,
}

impl Junk {
    pub const ALL: [Junk; 8] =
        [Junk::Temp, Junk::Thumbnails, Junk::Shaders, Junk::Internet, Junk::Chrome, Junk::Edge, Junk::Firefox, Junk::Reports];

    /// Program that owns this junk and may be using it right now.
    pub fn program(self) -> Option<&'static str> {
        match self {
            Junk::Chrome => Some("chrome.exe"),
            Junk::Edge => Some("msedge.exe"),
            Junk::Firefox => Some("firefox.exe"),
            _ => None,
        }
    }

    /// Folders holding this junk category, under `%LOCALAPPDATA%`. A `*` component stands for every
    /// folder at that level, such as browser profiles.
    ///
    /// Browsers: only caches they rebuild by themselves. `Service Worker`, `Network` (cookies),
    /// `Login Data` and the like sit next to these and must never be listed.
    fn places(self) -> &'static [&'static str] {
        match self {
            Junk::Temp => &["Temp"],
            Junk::Thumbnails => &[r"Microsoft\Windows\Explorer"],
            Junk::Shaders => &["D3DSCache"],
            // Sibling folders next to `IE` hold open Outlook and Word attachments.
            Junk::Internet => &[r"Microsoft\Windows\INetCache\IE"],
            Junk::Reports => &[r"Microsoft\Windows\WER", "CrashDumps"],
            Junk::Chrome => &[
                r"Google\Chrome\User Data\*\Cache",
                r"Google\Chrome\User Data\*\Code Cache",
                r"Google\Chrome\User Data\*\GPUCache",
                r"Google\Chrome\User Data\ShaderCache",
                r"Google\Chrome\User Data\GrShaderCache",
            ],
            Junk::Edge => &[
                r"Microsoft\Edge\User Data\*\Cache",
                r"Microsoft\Edge\User Data\*\Code Cache",
                r"Microsoft\Edge\User Data\*\GPUCache",
                r"Microsoft\Edge\User Data\ShaderCache",
                r"Microsoft\Edge\User Data\GrShaderCache",
            ],
            Junk::Firefox => &[
                r"Mozilla\Firefox\Profiles\*\cache2",
                // Firefox from the Microsoft Store.
                r"Packages\Mozilla.Firefox_n80bbvh6b1yt2\LocalCache\Local\Mozilla\Firefox\Profiles\*\cache2",
            ],
        }
    }

    /// Only match files directly inside the folder whose name matches this pattern.
    fn only(self) -> Option<fn(&str) -> bool> {
        match self {
            Junk::Thumbnails => Some(|name| name.starts_with("thumbcache_") && name.ends_with(".db")),
            _ => None,
        }
    }

    fn keep_ms(self) -> i64 {
        if self == Junk::Temp { TEMP_KEEP_MS } else { 0 }
    }
}

/// Measure junk category `junk` under `local` (`%LOCALAPPDATA%`) without modifying anything.
pub fn measure(local: &Path, junk: Junk, now_ms: i64) -> Tally {
    all_places(local, junk, now_ms, false)
}

/// Permanently delete junk category `junk`. Returns what was removed.
pub fn clean(local: &Path, junk: Junk, now_ms: i64) -> Tally {
    all_places(local, junk, now_ms, true)
}

fn all_places(local: &Path, junk: Junk, now_ms: i64, delete: bool) -> Tally {
    let mut tally = Tally::default();
    for place in junk.places() {
        for root in expand(local, place) {
            sweep(&root, junk, now_ms, delete, &mut tally);
        }
    }
    tally
}

/// Real folder, not a junction or symlink: its contents would live elsewhere.
fn is_plain_dir(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|meta| meta.is_dir() && !is_link(&meta))
}

/// Folders `place` stands for, with `*` replaced by each real folder at that level.
fn expand(local: &Path, place: &str) -> Vec<PathBuf> {
    let Some((above, below)) = place.split_once(r"\*\") else { return vec![local.join(place)] };
    let above = local.join(above);
    if !is_plain_dir(&above) {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(&above) else { return Vec::new() };
    entries.flatten().map(|entry| entry.path()).filter(|path| is_plain_dir(path)).map(|path| path.join(below)).collect()
}

fn sweep(root: &Path, junk: Junk, now_ms: i64, delete: bool, tally: &mut Tally) {
    if !is_plain_dir(root) {
        return;
    }
    let old = |meta: &std::fs::Metadata| {
        use std::os::windows::fs::MetadataExt;
        // Extracted files preserve old modification dates, so check creation time as well.
        let newest = modified_ms(meta).max(unix_ms(meta.creation_time()));
        junk.keep_ms() == 0 || now_ms - newest > junk.keep_ms()
    };
    let mut pending = vec![exact(root)];
    // Parent folders always precede child folders, so delete in reverse order.
    let mut folders: Vec<PathBuf> = Vec::new();
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if is_link(&meta) {
                continue;
            }
            let path = exact(&entry.path());
            if meta.is_dir() {
                if junk.only().is_none() {
                    // Check age before deleting contents, since deletion updates the folder's modification time.
                    if old(&meta) {
                        folders.push(path.clone());
                    }
                    pending.push(path);
                }
                continue;
            }
            let wanted = junk.only().is_none_or(|only| only(&entry.file_name().to_string_lossy().to_lowercase()));
            if !wanted || !old(&meta) {
                continue;
            }
            if delete && std::fs::remove_file(&path).is_err() {
                tally.left += 1;
                continue;
            }
            tally.bytes += meta.len();
            tally.files += 1;
        }
    }
    if delete {
        for folder in folders.iter().rev() {
            // If anything remains inside, Windows refuses removal as intended.
            let _ = std::fs::remove_dir(folder);
        }
    }
}
