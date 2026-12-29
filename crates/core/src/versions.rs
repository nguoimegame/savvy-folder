//! Nhận ra các phiên bản của một tài liệu qua tên, và so phần chữ theo dòng.

use std::collections::BTreeMap;

use serde::Serialize;

/// Loại file người ta hay lưu thành nhiều phiên bản.
pub const DOCUMENTS: [&str; 17] = ["doc", "docx", "docm", "xls", "xlsx", "xlsm", "ppt", "pptx", "odt", "ods", "odp", "pdf", "txt", "md", "rtf", "csv", "psd"];
const WORDS: [&str; 9] = ["final", "draft", "copy", "cuoi", "cuối", "moi", "mới", "sua", "sửa"];
const NUMBERED: [&str; 5] = ["v", "ver", "version", "rev", "lần"];
/// Quá chừng này dòng thì chỉ so phần đầu, vì bảng so là tích số dòng hai bên.
const LINES: usize = 2000;
const CONTEXT: usize = 2;

fn digits(token: &str) -> bool {
    !token.is_empty() && token.bytes().all(|b| b.is_ascii_digit())
}

fn marker(token: &str) -> bool {
    let word = token.trim_end_matches(|c: char| c.is_ascii_digit());
    WORDS.contains(&word) || (word.len() < token.len() && NUMBERED.contains(&word))
}

/// `yyyymmdd` hay `ddmmyyyy` viết liền.
fn date(token: &str) -> bool {
    token.len() == 8 && digits(token) && (token.starts_with("20") || token[4..].starts_with("20"))
}

/// Số từ cuối tên là dấu phiên bản; 0 là không còn gì để cắt.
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
        // `v1.2`: số lẻ sau dấu chấm đi theo `v1`.
        if digits(b) && b.len() <= 2 && marker(a) {
            return 2;
        }
    }
    usize::from(marker(last) || date(last))
}

/// Tên (không đuôi) đã bỏ các dấu phiên bản ở cuối, viết thường.
pub fn stem(name: &str) -> String {
    let mut name = name.trim().to_lowercase();
    // `(2)` do Windows thêm khi trùng tên.
    while let Some(open) = name.strip_suffix(')').and_then(|rest| rest.rfind('(').filter(|&at| digits(&rest[at + 1..]) && !rest[..at].trim().is_empty())) {
        name.truncate(open);
        name.truncate(name.trim_end().len());
    }
    let mut tokens: Vec<&str> = name.split(|c: char| " _-.[]".contains(c)).filter(|t| !t.is_empty()).collect();
    // Tên chỉ toàn dấu ngăn thì không gom với nhau.
    if tokens.is_empty() {
        return name;
    }
    loop {
        let cut = tail(&tokens);
        // Cắt hết thì tên chỉ toàn dấu phiên bản (`final.docx`): giữ nguyên.
        if cut == 0 || cut >= tokens.len() {
            return tokens.join(" ");
        }
        tokens.truncate(tokens.len() - cut);
    }
}

/// Các nhóm từ hai file cùng tên gốc và đuôi; mỗi nhóm là chỉ số trong `files`, mới sửa nhất đứng đầu.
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
    /// `+` thêm, `-` bỏ, khoảng trắng giữ nguyên, `…` đoạn giống nhau được lược.
    pub mark: char,
    pub text: String,
}

/// Các dòng đem so, và còn dòng nào phía sau không. Dòng cuối của phần chữ bị cắt có thể chỉ là nửa dòng.
fn head((text, more): (&str, bool)) -> (Vec<&str>, bool) {
    let mut lines: Vec<&str> = text.lines().take(LINES + 1).collect();
    let long = lines.len() > LINES;
    if long || (more && lines.len() > 1) {
        lines.pop();
    }
    (lines, more || long)
}

/// Khác biệt theo dòng từ `old` sang `new`, chỉ kèm vài dòng quanh chỗ khác. Rỗng khi giống nhau.
/// Mỗi bên là phần chữ đọc được và file còn phần sau hay không. `true`: mới so phần đầu.
pub fn diff_lines(old: (&str, bool), new: (&str, bool)) -> (Vec<Line>, bool) {
    let ((a, a_more), (b, b_more)) = (head(old), head(new));
    // `rest[i][j]`: số dòng chung dài nhất của `a[i..]` và `b[j..]`.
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
    // Một bên hết phần đọc được trước: các dòng cuối của bên kia có thể vẫn còn ở phần chưa đọc.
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
