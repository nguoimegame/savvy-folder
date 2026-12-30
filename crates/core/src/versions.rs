//! Detect versions of a document by name and diff their text line by line.

use std::collections::BTreeMap;

use serde::Serialize;

/// File types commonly saved as multiple versions.
pub const DOCUMENTS: [&str; 17] = ["doc", "docx", "docm", "xls", "xlsx", "xlsm", "ppt", "pptx", "odt", "ods", "odp", "pdf", "txt", "md", "rtf", "csv", "psd"];
const WORDS: [&str; 9] = ["final", "draft", "copy", "cuoi", "cuối", "moi", "mới", "sua", "sửa"];
const NUMBERED: [&str; 5] = ["v", "ver", "version", "rev", "lần"];
/// Beyond this many lines, compare only the beginning, since the diff table size is the product
/// of both line counts.
const LINES: usize = 2000;
const CONTEXT: usize = 2;

fn digits(token: &str) -> bool {
    !token.is_empty() && token.bytes().all(|b| b.is_ascii_digit())
}

fn marker(token: &str) -> bool {
    let word = token.trim_end_matches(|c: char| c.is_ascii_digit());
    WORDS.contains(&word) || (word.len() < token.len() && NUMBERED.contains(&word))
}

/// `yyyymmdd` or `ddmmyyyy` without separators.
fn date(token: &str) -> bool {
    token.len() == 8 && digits(token) && (token.starts_with("20") || token[4..].starts_with("20"))
}

/// Number of trailing tokens that are version markers; 0 means nothing left to strip.
fn tail(tokens: &[&str]) -> usize {
    let [.., last] = tokens else { return 0 };
    if let [.., a, b, c] = tokens
        && [a, b, c].iter().all(|t| digits(t))
        && (a.len() == 4 || c.len() == 4)
    {
        return 3;
    }
    if let [.., a, b] = tokens {
        if matches!((*a, *b), ("bản", "sao") | ("sao", "chép")) || (NUMBERED.contains(a) && digits(b)) {
            return 2;
        }
        // `v1.2`: minor number after the dot attaches to `v1`.
        if digits(b) && b.len() <= 2 && marker(a) {
            return 2;
        }
    }
    usize::from(marker(last) || date(last))
}

/// Stem (without extension) with trailing version markers stripped, lowercased.
pub fn stem(name: &str) -> String {
    let mut name = name.trim().to_lowercase();
    // `(2)` appended by Windows on name collision.
    while let Some(open) = name.strip_suffix(')').and_then(|rest| rest.rfind('(').filter(|&at| digits(&rest[at + 1..]) && !rest[..at].trim().is_empty())) {
        name.truncate(open);
        name.truncate(name.trim_end().len());
    }
    let mut tokens: Vec<&str> = name.split(|c: char| " _-.[]".contains(c)).filter(|t| !t.is_empty()).collect();
    // Do not group names consisting solely of separators.
    if tokens.is_empty() {
        return name;
    }
    loop {
        let cut = tail(&tokens);
        // If stripping leaves nothing, the name is all version markers (`final.docx`): keep as is.
        if cut == 0 || cut >= tokens.len() {
            return tokens.join(" ");
        }
        tokens.truncate(tokens.len() - cut);
    }
}

/// Groups of two or more files sharing the same base name and extension; each group holds indices
/// into `files`, most recently modified first.
pub fn group(files: &[(&str, i64)]) -> Vec<Vec<usize>> {
    let mut found: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (at, (name, _)) in files.iter().enumerate() {
        let (base, ext) = name.rsplit_once('.').unwrap_or((name, ""));
        found.entry((stem(base), ext.to_lowercase())).or_default().push(at);
    }
    found
        .into_values()
        .filter(|g| g.len() > 1)
        .map(|mut g| {
            g.sort_by_key(|&at| std::cmp::Reverse(files[at].1));
            g
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    /// `+` added, `-` removed, space unchanged, `…` elided matching span.
    pub mark: char,
    pub text: String,
}

/// Lines to compare and whether more lines follow. The last line of truncated text may be a
/// partial line.
fn head((text, more): (&str, bool)) -> (Vec<&str>, bool) {
    let mut lines: Vec<&str> = text.lines().take(LINES + 1).collect();
    let long = lines.len() > LINES;
    if long || (more && lines.len() > 1) {
        lines.pop();
    }
    (lines, more || long)
}

/// Line diff from `old` to `new` with a few lines of surrounding context; empty if identical.
/// Each side provides the text read and whether more remains in the file. `true` means only the
/// beginning was compared.
pub fn diff_lines(old: (&str, bool), new: (&str, bool)) -> (Vec<Line>, bool) {
    let ((a, a_more), (b, b_more)) = (head(old), head(new));
    // `rest[i][j]`: length of the longest common subsequence of `a[i..]` and `b[j..]`.
    let mut rest = vec![vec![0u16; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            rest[i][j] = if a[i] == b[j] { rest[i + 1][j + 1] + 1 } else { rest[i + 1][j].max(rest[i][j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut all = Vec::new();
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            all.push((' ', a[i]));
            (i, j) = (i + 1, j + 1);
        } else if i < a.len() && (j == b.len() || rest[i + 1][j] >= rest[i][j + 1]) {
            all.push(('-', a[i]));
            i += 1;
        } else {
            all.push(('+', b[j]));
            j += 1;
        }
    }
    // One side ran out of read text first: the other's trailing lines may exist in the unread tail.
    let tail = all.iter().rposition(|line| line.0 == ' ').map_or(0, |at| at + 1);
    if tail > 0 && ((b_more && all[tail..].iter().all(|line| line.0 == '-')) || (a_more && all[tail..].iter().all(|line| line.0 == '+'))) {
        all.truncate(tail);
    }
    let changed: Vec<usize> = (0..all.len()).filter(|&at| all[at].0 != ' ').collect();
    let mut lines: Vec<Line> = Vec::new();
    let mut next = 0;
    for &at in &changed {
        let from = at.saturating_sub(CONTEXT).max(next);
        let to = (at + CONTEXT + 1).min(all.len());
        if from >= to {
            continue;
        }
        if from > next {
            lines.push(Line { mark: '…', text: String::new() });
        }
        lines.extend(all[from..to].iter().map(|&(mark, text)| Line { mark, text: text.to_string() }));
        next = to;
    }
    if !changed.is_empty() && next < all.len() {
        lines.push(Line { mark: '…', text: String::new() });
    }
    (lines, a_more || b_more)
}
