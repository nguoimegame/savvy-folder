//! Folder roundup: files that can probably be removed, each with a reason.

use std::collections::HashSet;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::attributes::{is_link, is_off_limits};
use crate::cleanup::{INSTALLER_AGE_MS, is_installer};
use crate::clock::unix_ms;
use crate::duplicates::{self, DupFile};
use crate::path::{exact, is_ambiguous};
use crate::text::fold;
use crate::versions;

const DAY_MS: i64 = 86_400_000;
/// Recently downloaded installers may be a newer version of an existing app, not yet installed.
const JUST_GOT_MS: i64 = 7 * DAY_MS;
const UNUSED_MS: i64 = 180 * DAY_MS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Installer,
    Duplicate,
    OldVersion,
    Unused,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    pub modified_ms: i64,
    /// Last time the file was seen downloaded, modified, or opened.
    pub used_ms: i64,
    /// File kept in place of this one: a duplicate or a newer version.
    pub kept: Option<String>,
    /// Installed program that appears to come from this installer.
    pub program: Option<String>,
    /// When the file arrived in this folder: creation date, or modified date if later.
    #[serde(skip)]
    got_ms: i64,
    /// Size and modified time of the kept file at the time of inspection.
    #[serde(skip)]
    kept_was: (u64, i64),
}

/// Words that do not indicate which program an installer belongs to.
const NOISE: [&str; 26] = [
    "setup", "installer", "install", "win", "win32", "win64", "windows", "microsoft", "x64", "x86", "amd64", "arm64", "update", "desktop", "client", "user", "portable", "full",
    "free", "release", "stable", "latest", "online", "offline", "driver", "drivers",
];

fn words(text: &str) -> Vec<String> {
    fold(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Program in `programs` matching the installer `stem`, e.g. `ChromeSetup` and `Google Chrome`.
fn program_of<'a>(stem: &str, programs: &'a [String]) -> Option<&'a String> {
    let names: Vec<String> = words(stem).into_iter().filter_map(|mut word| {
        while let Some(shorter) = ["setup", "installer", "install"].iter().find_map(|end| word.strip_suffix(end)) {
            word.truncate(shorter.len());
        }
        (word.chars().filter(|c| c.is_alphabetic()).count() >= 4 && !NOISE.contains(&word.as_str())).then_some(word)
    }).collect();
    if names.is_empty() {
        return None;
    }
    // All words must match: `Google-Earth-Setup` does not belong to `Google Chrome`.
    programs.iter().find(|program| {
        let words = words(program);
        let whole = words.concat();
        names.iter().all(|name| words.contains(name) || (name.len() >= 6 && whole.starts_with(name.as_str())))
    })
}

/// Inspects direct files in `dir`. Each file belongs only to the first matching group, and a file
/// kept in place of another is not flagged as unused, so deleting the entire list still leaves one
/// copy.
pub fn look(dir: &Path, now_ms: i64, programs: &[String]) -> std::io::Result<Vec<Item>> {
    let mut left: Vec<Item> = Vec::new();
    for entry in std::fs::read_dir(exact(dir))?.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        let Ok(name) = entry.file_name().into_string() else { continue };
        if meta.is_dir() || is_link(&meta) || is_off_limits(meta.file_attributes()) || is_ambiguous(Path::new(&name)) {
            continue;
        }
        let modified_ms = unix_ms(meta.last_write_time());
        // On drives without access times, atime is 0 or old and will not skew the latest timestamp.
        let got_ms = modified_ms.max(unix_ms(meta.creation_time()));
        let used_ms = got_ms.max(unix_ms(meta.last_access_time()));
        left.push(Item { name, kind: Kind::Unused, size: meta.file_size(), modified_ms, used_ms, kept: None, program: None, got_ms, kept_was: (0, 0) });
    }
    let mut found: Vec<Item> = Vec::new();

    left.retain_mut(|item| {
        let path = Path::new(&item.name);
        let program = program_of(&path.file_stem().unwrap_or_default().to_string_lossy(), programs);
        if !is_installer(&item.name, program.is_some()) {
            return true;
        }
        let age = now_ms - item.got_ms;
        item.program = program.filter(|_| age > JUST_GOT_MS).cloned();
        if item.program.is_none() && age <= INSTALLER_AGE_MS {
            return true;
        }
        item.kind = Kind::Installer;
        found.push(item.clone());
        false
    });

    let mut kept: HashSet<String> = HashSet::new();
    let mut replaced = |left: &mut Vec<Item>, kind: Kind, keeper: &str, others: &[String]| {
        kept.insert(keeper.to_string());
        let kept_was = left.iter().find(|i| i.name == keeper).map_or((0, 0), |i| (i.size, i.modified_ms));
        left.retain_mut(|item| {
            if !others.contains(&item.name) {
                return true;
            }
            item.kind = kind;
            item.kept = Some(keeper.to_string());
            item.kept_was = kept_was;
            found.push(item.clone());
            false
        });
    };
    let mut copied: HashSet<String> = HashSet::new();
    let name_of = |path: &PathBuf| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    for group in duplicates::among(left.iter().map(|i| (DupFile { path: dir.join(&i.name), modified_ms: i.modified_ms }, i.size))) {
        let mut names: Vec<(usize, i64, String)> = group.files.iter().map(|f| (name_of(&f.path).chars().count(), f.modified_ms, name_of(&f.path))).collect();
        // The shortest name is usually the original: `a.pdf` rather than `a (1).pdf`.
        names.sort();
        let names: Vec<String> = names.into_iter().map(|n| n.2).collect();
        replaced(&mut left, Kind::Duplicate, &names[0], &names[1..]);
        copied.insert(names[0].clone());
    }

    let documents: Vec<(String, i64)> = left
        .iter()
        .filter(|i| Path::new(&i.name).extension().is_some_and(|e| versions::DOCUMENTS.iter().any(|d| e.eq_ignore_ascii_case(d))))
        .map(|i| (i.name.clone(), i.modified_ms))
        .collect();
    let listed: Vec<(&str, i64)> = documents.iter().map(|(name, modified)| (name.as_str(), *modified)).collect();
    for group in versions::group(&listed) {
        let names: Vec<String> = group.iter().map(|&at| documents[at].0.clone()).collect();
        // Do not also flag a file kept for a duplicate as an older version: deleting it would lose that content.
        let old: Vec<String> = names[1..].iter().filter(|name| !copied.contains(*name)).cloned().collect();
        if !old.is_empty() {
            replaced(&mut left, Kind::OldVersion, &names[0], &old);
        }
    }

    found.extend(left.into_iter().filter(|i| now_ms - i.used_ms > UNUSED_MS && !kept.contains(&i.name)));
    found.sort_by(|a, b| a.kind.cmp(&b.kind).then(b.size.cmp(&a.size)).then_with(|| a.name.cmp(&b.name)));
    Ok(found)
}

/// Whether this file and the file kept in its place are still unchanged since inspection.
pub fn unchanged(dir: &Path, item: &Item) -> bool {
    let is = |name: &str, was: (u64, i64)| {
        std::fs::symlink_metadata(exact(&dir.join(name))).is_ok_and(|meta| !is_link(&meta) && (meta.file_size(), unix_ms(meta.last_write_time())) == was)
    };
    is(&item.name, (item.size, item.modified_ms)) && item.kept.as_ref().is_none_or(|kept| is(kept, item.kept_was))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installers_are_matched_to_programs_by_name() {
        let programs: Vec<String> = ["Google Chrome", "Python 3.12.1 (64-bit)", "Node.js", "Microsoft Visual C++ 2015"].map(String::from).to_vec();
        let found = |stem: &str| program_of(stem, &programs).map(String::as_str);
        assert_eq!(found("ChromeSetup"), Some("Google Chrome"));
        assert_eq!(found("googlechromestandaloneenterprise64"), None);
        assert_eq!(found("python-3.12.1-amd64"), Some("Python 3.12.1 (64-bit)"));
        assert_eq!(found("node-v20.1.0-x64"), Some("Node.js"));
        // Same vendor, but a different program.
        assert_eq!(found("Google-Earth-Setup"), None);
        for other in ["setup", "Windows-Update", "VLC", "app", "12345"] {
            assert_eq!(found(other), None, "{other}");
        }
    }
}
