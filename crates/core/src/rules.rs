//! Sorting rules: which files in a folder should move where. Only suggests, never touches files.

use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::attributes::{is_link, is_off_limits};
use crate::clock::{local_date, modified_ms};
use crate::error::{ErrorCode, SfeError};
use crate::path::{exact, is_ambiguous, same_place};
use crate::text::fold;
use crate::zone;

const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SortRule {
    pub name: String,
    /// Only inspects files directly in this folder.
    pub folder: PathBuf,
    /// File extensions separated by `;`. Empty: all extensions.
    pub ext: String,
    pub name_has: String,
    /// Text contained in file contents, ignoring accents and case.
    pub text_has: String,
    /// Modified at least this many days ago. 0: ignored.
    pub older_days: u32,
    /// Domain the file was downloaded from, e.g. `github.com`.
    pub from_site: String,
    /// Destination folder, full or relative to `folder`; `{nam}` and `{thang}` use the file's
    /// modified date.
    pub dest: String,
}

/// A file that should be moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub name: String,
    pub rule: String,
    pub to: PathBuf,
    pub size: u64,
}

fn extensions(rule: &SortRule) -> impl Iterator<Item = &str> {
    rule.ext.split([';', ',', ' ']).map(|e| e.trim().trim_start_matches("*.").trim_start_matches('.')).filter(|e| !e.is_empty())
}

/// Whether this rule explicitly specifies what to do with files having extension `ext`.
pub fn names_ext(rule: &SortRule, ext: &str) -> bool {
    extensions(rule).any(|e| e.to_lowercase() == ext.to_lowercase())
}

/// Destination folder for a file modified in `month` of `year`.
fn target(rule: &SortRule, year: i32, month: u32) -> PathBuf {
    let dest = rule.dest.replace("{nam}", &year.to_string()).replace("{thang}", &format!("{month:02}"));
    rule.folder.join(dest.trim().replace('/', "\\"))
}

/// A rule must have a name, a full folder path, at least one condition, and a destination that
/// does not traverse upward.
pub fn check(rule: &SortRule) -> Result<(), SfeError> {
    let bad = |why: &str| Err(SfeError::new(ErrorCode::Invalid, why));
    if rule.name.trim().is_empty() {
        return bad("Luật cần có tên.");
    }
    if !rule.folder.is_absolute() {
        return bad("Thư mục nguồn phải là đường dẫn đầy đủ.");
    }
    if extensions(rule).next().is_none() && rule.name_has.trim().is_empty() && rule.text_has.trim().is_empty() && rule.from_site.trim().is_empty() && rule.older_days == 0 {
        return bad("Luật cần ít nhất một điều kiện.");
    }
    if !rule.from_site.trim().is_empty() && zone::wanted_site(&rule.from_site).is_none() {
        return bad("Tên trang tải về không hợp lệ.");
    }
    let dest = Path::new(rule.dest.trim());
    // Names like `a.` or `CON`: Windows creates hard-to-delete folders or resolves them elsewhere.
    if is_ambiguous(&rule.folder) || is_ambiguous(&target(rule, 2000, 1)) {
        return bad("Thư mục đích không hợp lệ.");
    }
    // Characters disallowed in Windows filenames: fail on save rather than at move time.
    if dest.components().any(|c| matches!(c, Component::Normal(name) if name.to_string_lossy().contains(['<', '>', ':', '"', '|', '?', '*']))) {
        return bad("Thư mục đích không hợp lệ.");
    }
    // `\x` and `C:x` depend on the current drive or working directory.
    let half = !dest.is_absolute() && dest.components().any(|c| matches!(c, Component::RootDir | Component::Prefix(_)));
    if rule.dest.trim().is_empty() || half || dest.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) || same_place(&target(rule, 2000, 1), &rule.folder) {
        return bad("Thư mục đích không hợp lệ.");
    }
    Ok(())
}

/// Allows matching a phrase even when broken across two lines.
fn one_line(text: &str) -> String {
    fold(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Direct files in `dir` matching a rule for that folder; earlier rules take priority. `text` is
/// only called after all other conditions match, since reading file contents is expensive.
pub fn plan(dir: &Path, rules: &[SortRule], now_ms: i64, mut text: impl FnMut(&Path) -> String) -> std::io::Result<Vec<Planned>> {
    let rules: Vec<&SortRule> = rules.iter().filter(|r| check(r).is_ok() && same_place(&r.folder, dir)).collect();
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let mut planned = Vec::new();
    for entry in std::fs::read_dir(exact(dir))? {
        let Ok(entry) = entry else { continue };
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() || is_link(&meta) || is_off_limits(meta.file_attributes()) {
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else { continue };
        let path = dir.join(&name);
        // The shell strips trailing dots and spaces: moving `a.txt.` could mistakenly move `a.txt`.
        if is_ambiguous(Path::new(&name)) {
            continue;
        }
        let folded = fold(&name);
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let modified = modified_ms(&meta);
        let mut read: Option<String> = None;
        let mut source: Option<Option<zone::Source>> = None;
        let found = rules.iter().find(|r| {
            let wanted: Vec<&str> = extensions(r).collect();
            (wanted.is_empty() || wanted.iter().any(|w| w.to_lowercase() == ext))
                && (r.name_has.trim().is_empty() || folded.contains(&fold(r.name_has.trim())))
                && (r.from_site.trim().is_empty() || source.get_or_insert_with(|| zone::source_of(&path)).as_ref().is_some_and(|s| zone::comes_from(s, &r.from_site)))
                && (r.older_days == 0 || now_ms - modified >= i64::from(r.older_days) * DAY_MS)
                && (r.text_has.trim().is_empty() || read.get_or_insert_with(|| one_line(&text(&path))).contains(&one_line(&r.text_has)))
        });
        if let Some(rule) = found {
            let (year, month, _) = local_date(modified);
            let to = target(rule, year, month);
            // If already inside the target year folder, there is nothing to move.
            if !same_place(&to, dir) {
                planned.push(Planned { name, rule: rule.name.clone(), to, size: meta.len() });
            }
        }
    }
    planned.sort_by_key(|p| p.name.to_lowercase());
    Ok(planned)
}
