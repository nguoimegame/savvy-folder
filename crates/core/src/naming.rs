//! Suggests a filename from text inside: date (if any) followed by the first title-like line.

use std::path::Path;

use crate::fileop::check_name;
use crate::text::fold;

/// Longer names are hard to read in a list.
const MOST: usize = 70;
/// Only look for a title and date near the beginning.
const LINES: usize = 40;

/// Strips characters disallowed by Windows, collapses whitespace, and trims at a word boundary.
/// Returns `None` if nothing usable remains.
pub fn clean(name: &str) -> Option<String> {
    let spaced: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let mut kept = String::new();
    for word in spaced.split_whitespace() {
        if !kept.is_empty() && kept.chars().count() + 1 + word.chars().count() > MOST {
            break;
        }
        if !kept.is_empty() {
            kept.push(' ');
        }
        kept.extend(word.chars().take(MOST));
    }
    let kept = kept.trim_matches([' ', '.', '-', '_', ',', ';']).to_string();
    // Some Windows versions also treat `Con. something` as a device name.
    let first = kept.split('.').next().unwrap_or("").trim_end();
    let device = check_name(first).is_err() && !first.is_empty();
    (!kept.is_empty() && !device && check_name(&kept).is_ok()).then_some(kept)
}

fn date(year: u32, month: u32, day: u32) -> Option<String> {
    let real = (1990..=2099).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day);
    real.then(|| format!("{year}-{month:02}-{day:02}"))
}

/// First date in the line: `31/12/2026`, `31-12-2026`, `2026-12-31`, `ngày 31 tháng 12 năm 2026`.
fn date_in(line: &str) -> Option<String> {
    let folded = fold(line);
    let numbers: Vec<&str> = folded.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).collect();
    if folded.contains("thang") && folded.contains("nam") && folded.contains("ngay") {
        let n: Vec<u32> = numbers.iter().filter_map(|s| s.parse().ok()).collect();
        if let Some(found) = n.windows(3).find_map(|w| date(w[2], w[1], w[0])) {
            return Some(found);
        }
    }
    folded.split(|c: char| !(c.is_ascii_digit() || "/-.".contains(c))).find_map(|piece| {
        let parts: Vec<&str> = piece.split(['/', '-', '.']).filter(|p| !p.is_empty()).collect();
        let [a, b, c] = parts[..] else { return None };
        let n = |s: &str| s.parse::<u32>().ok();
        if a.len() == 4 { date(n(a)?, n(b)?, n(c)?) } else if c.len() == 4 { date(n(c)?, n(b)?, n(a)?) } else { None }
    })
}

/// A line that reads like a title: mostly letters, at least two words.
fn is_title(line: &str) -> bool {
    let letters = line.chars().filter(|c| c.is_alphabetic()).count();
    let written = line.chars().filter(|c| !c.is_whitespace()).count();
    let folded = fold(line);
    // The national header appears at the top of every administrative document, so it does not
    // distinguish files.
    let header = folded.contains("cong hoa xa hoi") || folded.contains("doc lap") && folded.contains("hanh phuc");
    !header && letters >= 6 && letters * 2 >= written && line.split_whitespace().count() >= 2
}

/// Suggested name (without extension) from the content.
pub fn from_text(text: &str) -> Option<String> {
    let lines = || text.lines().map(|l| l.trim_start_matches(['#', '-', '*', ' ', '\t']).trim()).filter(|l| !l.is_empty()).take(LINES);
    let title = lines().find(|l| is_title(l))?;
    match lines().find_map(date_in) {
        // Do not prepend the date if the title line already includes it.
        Some(found) if date_in(title).is_none() => clean(&format!("{found} {title}")),
        _ => clean(title),
    }
}

/// Full name keeping the old file's extension, avoiding collisions with existing files in the
/// folder or names in `taken`.
pub fn unique(path: &Path, stem: &str, taken: &mut std::collections::HashSet<String>) -> String {
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let mut n = 1;
    loop {
        let name = if n == 1 { format!("{stem}{ext}") } else { format!("{stem} ({n}){ext}") };
        let there = path.with_file_name(&name);
        let free = crate::path::same_place(&there, path) || crate::path::exact(&there).symlink_metadata().is_err();
        if free && taken.insert(crate::path::key(&there)) {
            return name;
        }
        n += 1;
    }
}
