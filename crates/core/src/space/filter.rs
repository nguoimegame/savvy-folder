//! Bộ lọc theo tên, kích thước và tuổi cho Bản đồ dung lượng.

use std::cell::RefCell;

use unicode_normalization::char::{decompose_canonical, is_combining_mark};

use crate::error::{ErrorCode, SfeError};
use crate::text::fold;

const SECOND_MS: i64 = 1_000;
const MINUTE_MS: i64 = 60 * SECOND_MS;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
const WEEK_MS: i64 = 7 * DAY_MS;
const MONTH_MS: i64 = 30 * DAY_MS;
const YEAR_MS: i64 = 365 * DAY_MS;

const KB: u64 = 1_024;
const MB: u64 = 1_024 * KB;
const GB: u64 = 1_024 * MB;
const TB: u64 = 1_024 * GB;
const PB: u64 = 1_024 * TB;

const INVALID_NAME_CHARS: [char; 7] = ['<', '>', '|', '"', ':', '/', '\\'];

thread_local! {
    static FOLD_BUF: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Bỏ dấu và chữ hoa vào bộ đệm có sẵn; kết quả khớp tuyệt đối với `crate::text::fold`.
pub(crate) fn fold_into(s: &str, buf: &mut String) {
    buf.clear();
    if s.is_ascii() {
        buf.push_str(s);
        buf.make_ascii_lowercase();
        return;
    }
    for ch in s.chars() {
        if ch.is_ascii() {
            buf.push(ch.to_ascii_lowercase());
        } else {
            decompose_canonical(ch, |d| {
                if is_combining_mark(d) {
                    return;
                }
                let d = if d == 'đ' || d == 'Đ' { 'd' } else { d };
                if d.is_ascii() {
                    buf.push(d.to_ascii_lowercase());
                } else {
                    buf.extend(d.to_lowercase());
                }
            });
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum NamePattern {
    /// Khớp cả tên với `*` và `?` trên chuỗi đã bỏ dấu.
    Glob(Vec<char>),
    /// Khớp chuỗi con trên chuỗi đã bỏ dấu.
    Contains(String),
}

impl NamePattern {
    fn from_raw(raw: &str) -> Option<Self> {
        if raw.contains(INVALID_NAME_CHARS) {
            return None;
        }
        let folded = fold(raw);
        if folded.is_empty() {
            return None;
        }
        if folded.contains(['*', '?']) {
            Some(Self::Glob(folded.chars().collect()))
        } else {
            Some(Self::Contains(folded))
        }
    }

    fn matches(&self, folded_name: &str) -> bool {
        match self {
            Self::Glob(pat) => glob_match(pat, folded_name),
            Self::Contains(needle) => folded_name.contains(needle.as_str()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CmpOp {
    Greater,
    Less,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SizeRule {
    op: CmpOp,
    bytes: u64,
    negated: bool,
}

impl SizeRule {
    fn matches(self, size: u64) -> bool {
        let hit = match self.op {
            CmpOp::Greater => size > self.bytes,
            CmpOp::Less => size < self.bytes,
        };
        if self.negated { !hit } else { hit }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AgeRule {
    op: CmpOp,
    cutoff_ms: i64,
    negated: bool,
}

impl AgeRule {
    fn matches(self, modified_ms: i64) -> bool {
        // Tuổi > D tương đương modified_ms < now_ms - D; tuổi < D tương đương modified_ms > now_ms - D.
        let hit = match self.op {
            CmpOp::Greater => modified_ms < self.cutoff_ms,
            CmpOp::Less => modified_ms > self.cutoff_ms,
        };
        if self.negated { !hit } else { hit }
    }
}

/// Bộ lọc chuỗi dạng `*.jpg;>1mb;<3months`. Giá trị mặc định không lọc mục nào.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    include_names: Vec<NamePattern>,
    exclude_names: Vec<NamePattern>,
    size_rules: Vec<SizeRule>,
    age_rules: Vec<AgeRule>,
}

impl Filter {
    /// Phân tích chuỗi lọc tại thời điểm `now_ms` (mili giây Unix).
    pub fn parse(text: &str, now_ms: i64) -> Result<Filter, SfeError> {
        let mut filter = Filter::default();
        for raw in text.split(';') {
            let token = raw.trim();
            if token.is_empty() {
                continue;
            }
            let (negated, body) = match token.strip_prefix('|') {
                Some(rest) => {
                    let rest = rest.trim_start();
                    if rest.is_empty() || rest.starts_with('|') {
                        return Err(invalid(token));
                    }
                    (true, rest)
                }
                None => (false, token),
            };
            if let Some(rest) = body.strip_prefix('>') {
                filter.push_comparison(CmpOp::Greater, rest, negated, now_ms, token)?;
            } else if let Some(rest) = body.strip_prefix('<') {
                filter.push_comparison(CmpOp::Less, rest, negated, now_ms, token)?;
            } else {
                let Some(pattern) = NamePattern::from_raw(body) else {
                    return Err(invalid(token));
                };
                if negated {
                    filter.exclude_names.push(pattern);
                } else {
                    filter.include_names.push(pattern);
                }
            }
        }
        Ok(filter)
    }

    pub fn is_empty(&self) -> bool {
        self.include_names.is_empty()
            && self.exclude_names.is_empty()
            && self.size_rules.is_empty()
            && self.age_rules.is_empty()
    }

    /// Có điều kiện theo tên không; không có thì `matches` không đọc `name`.
    pub(super) fn uses_names(&self) -> bool {
        !self.include_names.is_empty() || !self.exclude_names.is_empty()
    }

    pub fn matches(&self, name: &str, size: u64, modified_ms: i64) -> bool {
        if !self.size_rules.iter().all(|r| r.matches(size)) {
            return false;
        }
        if !self.age_rules.iter().all(|r| r.matches(modified_ms)) {
            return false;
        }
        if !self.uses_names() {
            return true;
        }
        FOLD_BUF.with_borrow_mut(|folded| {
            fold_into(name, folded);
            let folded = folded.as_str();
            if !self.include_names.is_empty()
                && !self.include_names.iter().any(|p| p.matches(folded))
            {
                return false;
            }
            !self.exclude_names.iter().any(|p| p.matches(folded))
        })
    }

    fn push_comparison(
        &mut self,
        op: CmpOp,
        rest: &str,
        negated: bool,
        now_ms: i64,
        token: &str,
    ) -> Result<(), SfeError> {
        let (num, unit) = split_number_unit(rest).ok_or_else(|| invalid(token))?;
        match parse_unit(unit).ok_or_else(|| invalid(token))? {
            Unit::Size(factor) => {
                let bytes = scale_u64(num, factor).ok_or_else(|| invalid(token))?;
                self.size_rules.push(SizeRule { op, bytes, negated });
            }
            Unit::Age(factor) => {
                let duration_ms = scale_i64(num, factor).ok_or_else(|| invalid(token))?;
                let cutoff_ms = now_ms.saturating_sub(duration_ms);
                self.age_rules.push(AgeRule { op, cutoff_ms, negated });
            }
        }
        Ok(())
    }
}

enum Unit {
    Size(u64),
    Age(i64),
}

fn parse_unit(unit: &str) -> Option<Unit> {
    match unit.to_ascii_lowercase().as_str() {
        "b" | "byte" | "bytes" => Some(Unit::Size(1)),
        "kb" | "kib" | "kilobyte" | "kilobytes" => Some(Unit::Size(KB)),
        "mb" | "mib" | "megabyte" | "megabytes" => Some(Unit::Size(MB)),
        "gb" | "gib" | "gigabyte" | "gigabytes" => Some(Unit::Size(GB)),
        "tb" | "tib" | "terabyte" | "terabytes" => Some(Unit::Size(TB)),
        "pb" | "pib" | "petabyte" | "petabytes" => Some(Unit::Size(PB)),
        "s" | "sec" | "secs" | "second" | "seconds" => Some(Unit::Age(SECOND_MS)),
        "min" | "mins" | "minute" | "minutes" => Some(Unit::Age(MINUTE_MS)),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some(Unit::Age(HOUR_MS)),
        "d" | "day" | "days" => Some(Unit::Age(DAY_MS)),
        "w" | "wk" | "wks" | "week" | "weeks" => Some(Unit::Age(WEEK_MS)),
        "mo" | "mos" | "month" | "months" => Some(Unit::Age(MONTH_MS)),
        "y" | "yr" | "yrs" | "year" | "years" => Some(Unit::Age(YEAR_MS)),
        _ => None,
    }
}

fn split_number_unit(rest: &str) -> Option<(&str, &str)> {
    let rest = rest.trim_start();
    let split = rest
        .bytes()
        .position(|b| !(b.is_ascii_digit() || b == b'.'))
        .unwrap_or(rest.len());
    let num = &rest[..split];
    let unit = rest[split..].trim();
    if num.is_empty()
        || unit.is_empty()
        || num.ends_with('.')
        || !num.bytes().any(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some((num, unit))
}

fn scale_u64(num: &str, factor: u64) -> Option<u64> {
    if !num.contains('.') {
        return num.parse::<u64>().ok()?.checked_mul(factor);
    }
    let value: f64 = num.parse().ok()?;
    let scaled = (value * factor as f64).round();
    if !scaled.is_finite() || scaled < 0.0 || scaled >= u64::MAX as f64 {
        return None;
    }
    Some(scaled as u64)
}

fn scale_i64(num: &str, factor: i64) -> Option<i64> {
    if !num.contains('.') {
        return num.parse::<i64>().ok()?.checked_mul(factor);
    }
    let value: f64 = num.parse().ok()?;
    let scaled = (value * factor as f64).round();
    if !scaled.is_finite() || scaled < 0.0 || scaled >= i64::MAX as f64 {
        return None;
    }
    Some(scaled as i64)
}

fn invalid(token: &str) -> SfeError {
    SfeError::new(
        ErrorCode::Invalid,
        format!("Không hiểu điều kiện \"{token}\". Ví dụ: *.jpg;>1mb;<3months"),
    )
}

/// So khớp mẫu có `*` và `?` trên cả chuỗi bằng vòng lặp quay lui một dấu `*`, không đệ quy.
pub(crate) fn glob_match(pat: &[char], text: &str) -> bool {
    let mut p = 0;
    let mut t = 0;
    let mut star_p: Option<usize> = None;
    let mut star_t = 0;

    while let Some(ch) = text[t..].chars().next() {
        if p < pat.len() && (pat[p] == '?' || pat[p] == ch) {
            p += 1;
            t += ch.len_utf8();
        } else if p < pat.len() && pat[p] == '*' {
            star_p = Some(p);
            star_t = t;
            p += 1;
        } else if let Some(sp) = star_p {
            p = sp + 1;
            let Some(skipped) = text[star_t..].chars().next() else {
                return false;
            };
            star_t += skipped.len_utf8();
            t = star_t;
        } else {
            return false;
        }
    }

    while p < pat.len() && pat[p] == '*' {
        p += 1;
    }
    p == pat.len()
}
