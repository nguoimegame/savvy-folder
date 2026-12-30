//! Everything-style search query: space is "and", `|` is "or", `!` is "not".

use crate::error::{ErrorCode, SfeError};
use crate::space::filter::glob_match;
use crate::text::fold;
use crate::win::{local_date, local_midnight_ms};

const DAY_MS: i64 = 86_400_000;

/// An item being tested. Name and path have been passed through `text::fold`.
pub struct Item<'a> {
    pub name: &'a str,
    /// Path relative to the search folder, including the name. Called only when the query contains `\`.
    pub path: &'a dyn Fn() -> String,
    pub size: u64,
    pub modified_ms: i64,
    pub folder: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Cond {
    Folder(bool),
    /// From, to; inclusive on both ends.
    Size(u64, u64),
    /// From, to; exclusive on the upper end.
    Modified(i64, i64),
    Ext(Vec<String>),
    Name(String),
    NameGlob(Vec<char>),
    Path(String),
    PathGlob(Vec<char>),
}

impl Cond {
    /// Run cheaper checks first.
    fn cost(&self) -> u8 {
        match self {
            Cond::Folder(_) | Cond::Size(..) | Cond::Modified(..) => 0,
            Cond::Ext(_) => 1,
            Cond::Name(_) => 2,
            Cond::NameGlob(_) => 3,
            Cond::Path(_) | Cond::PathGlob(_) => 4,
        }
    }

    fn matches(&self, item: &Item) -> bool {
        match self {
            Cond::Folder(folder) => item.folder == *folder,
            Cond::Size(from, to) => (*from..=*to).contains(&item.size),
            Cond::Modified(from, to) => (*from..*to).contains(&item.modified_ms),
            Cond::Ext(list) => !item.folder && extension(item.name).is_some_and(|ext| list.iter().any(|e| e == ext)),
            Cond::Name(text) => item.name.contains(text.as_str()),
            Cond::NameGlob(pattern) => glob_match(pattern, item.name),
            Cond::Path(text) => (item.path)().contains(text.as_str()),
            Cond::PathGlob(pattern) => {
                let path = (item.path)();
                let starts = std::iter::once(0).chain(path.match_indices('\\').map(|(at, _)| at + 1));
                starts.into_iter().any(|at| glob_match(pattern, &path[at..]))
            }
        }
    }
}

/// File extension following `Path::extension` rules: `.gitignore` has no extension.
fn extension(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty()).then_some(ext)
}

/// A clause: all conditions must hold, or negated if `!` is set.
#[derive(Debug, Clone, PartialEq)]
struct Alt {
    negated: bool,
    conds: Vec<Cond>,
}

impl Alt {
    fn matches(&self, item: &Item) -> bool {
        // Folders have no size, so size filters (even negated) never match them.
        if item.folder && self.conds.iter().any(|c| matches!(c, Cond::Size(..))) {
            return false;
        }
        self.conds.iter().all(|c| c.matches(item)) != self.negated
    }

    /// Name substring, if this clause requires nothing else.
    fn plain_name(&self) -> Option<&str> {
        match self.conds.as_slice() {
            [Cond::Name(text)] if !self.negated => Some(text),
            _ => None,
        }
    }
}

/// All groups must match; a group matches when any of its clauses matches.
#[derive(Debug, Clone, Default)]
pub struct Query {
    /// In the order written by the user.
    groups: Vec<Vec<Alt>>,
    /// Evaluation order, cheapest group first.
    order: Vec<usize>,
}

impl PartialEq for Query {
    fn eq(&self, other: &Self) -> bool {
        self.groups == other.groups
    }
}

impl Query {
    /// `now_ms` is the reference timestamp for terms like `dm:7days`. Incomplete terms are ignored.
    pub fn parse(text: &str, now_ms: i64) -> Result<Query, SfeError> {
        let mut groups: Vec<Vec<Alt>> = Vec::new();
        // Group of the last parsed clause so `|` knows where to attach; `None` if that clause is
        // incomplete.
        let mut last = None;
        let mut join = None;
        for token in tokens(text) {
            let Token::Term(chars) = token else {
                join = last;
                continue;
            };
            let Some(alt) = term(&chars, now_ms)? else {
                last = join.take();
                continue;
            };
            let at = join.take().unwrap_or_else(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[at].push(alt);
            last = Some(at);
        }
        let mut order: Vec<usize> = (0..groups.len()).collect();
        order.sort_by_key(|&at| groups[at].iter().flat_map(|alt| &alt.conds).map(Cond::cost).max());
        Ok(Query { groups, order })
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    pub fn matches(&self, item: &Item) -> bool {
        self.order.iter().all(|&at| self.groups[at].iter().any(|alt| alt.matches(item)))
    }

    /// Whether the query has any size or modified-date filter.
    pub(crate) fn needs_details(&self) -> bool {
        self.groups.iter().flatten().flat_map(|alt| &alt.conds).any(|c| matches!(c, Cond::Size(..) | Cond::Modified(..)))
    }

    /// Longest substring every matching item's name must contain, for fast pre-filtering.
    pub(crate) fn anchor(&self) -> Option<String> {
        let required = self.groups.iter().filter_map(|group| match group.as_slice() {
            [alt] if !alt.negated => Some(&alt.conds),
            _ => None,
        });
        let texts = required.flatten().filter_map(|cond| match cond {
            Cond::Name(text) => Some(text.clone()),
            Cond::NameGlob(pattern) => {
                let literals = pattern.split(|c| matches!(c, '*' | '?')).map(|part| part.iter().collect::<String>());
                literals.max_by_key(String::len)
            }
            Cond::Ext(list) if list.len() == 1 => Some(format!(".{}", list[0])),
            _ => None,
        });
        texts.filter(|text| !text.is_empty()).max_by_key(String::len)
    }

    /// Every item matching this query definitely matches `older`. May return `false` even when true.
    pub fn narrows(&self, older: &Query) -> bool {
        let implies = |new: &Vec<Alt>, old: &Vec<Alt>| {
            let longer = || match (new.as_slice(), old.as_slice()) {
                ([new], [old]) => Some(new.plain_name()?.contains(old.plain_name()?)),
                _ => None,
            };
            new == old || longer() == Some(true)
        };
        self.groups.len() >= older.groups.len() && self.groups.iter().zip(&older.groups).all(|(new, old)| implies(new, old))
    }
}

enum Token {
    Or,
    /// Each character along with whether it is inside quotes.
    Term(Vec<(char, bool)>),
}

fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut term = Vec::new();
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => term.push((c, true)),
            _ if c.is_whitespace() || c == '|' => {
                if !term.is_empty() {
                    out.push(Token::Term(std::mem::take(&mut term)));
                }
                if c == '|' {
                    out.push(Token::Or);
                }
            }
            _ => term.push((c, false)),
        }
    }
    if !term.is_empty() {
        out.push(Token::Term(term));
    }
    out
}

/// Reason a filter term cannot be used.
enum Bad {
    /// The user is still typing.
    Unfinished,
    Wrong,
}

fn term(chars: &[(char, bool)], now_ms: i64) -> Result<Option<Alt>, SfeError> {
    let bangs = chars.iter().take_while(|&&c| c == ('!', false)).count();
    match conditions(&chars[bangs..], now_ms) {
        Ok(conds) => Ok(Some(Alt { negated: bangs % 2 == 1, conds })),
        Err(Bad::Unfinished) => Ok(None),
        Err(Bad::Wrong) => {
            let written: String = chars.iter().map(|&(c, _)| c).collect();
            let message = format!("Không hiểu điều kiện \"{written}\". Ví dụ: ke hoach ext:docx size:>1mb dm:7days");
            Err(SfeError::new(ErrorCode::Invalid, message))
        }
    }
}

fn conditions(chars: &[(char, bool)], now_ms: i64) -> Result<Vec<Cond>, Bad> {
    let Some(colon) = chars.iter().position(|&c| c == (':', false)) else {
        return Ok(vec![text_condition(chars)?]);
    };
    let lower = |part: &[(char, bool)]| part.iter().flat_map(|(c, _)| c.to_lowercase()).collect::<String>();
    let rest = &chars[colon + 1..];
    let value = lower(rest);
    let cond = match lower(&chars[..colon]).as_str() {
        kind @ ("file" | "folder") => {
            let mut conds = vec![Cond::Folder(kind == "folder")];
            match conditions(rest, now_ms) {
                Ok(more) => conds.extend(more),
                Err(Bad::Unfinished) => {}
                Err(Bad::Wrong) => return Err(Bad::Wrong),
            }
            return Ok(conds);
        }
        "ext" => {
            let list: Vec<String> = value.split(';').map(|e| fold(e.trim_start_matches('.'))).filter(|e| !e.is_empty()).collect();
            if list.is_empty() {
                return Err(Bad::Unfinished);
            }
            Cond::Ext(list)
        }
        "size" => size(&value)?,
        "dm" => modified(&value, now_ms)?,
        _ => return Err(Bad::Wrong),
    };
    Ok(vec![cond])
}

fn text_condition(chars: &[(char, bool)]) -> Result<Cond, Bad> {
    if chars.iter().any(|&(c, quoted)| !quoted && matches!(c, '<' | '>')) {
        return Err(Bad::Wrong);
    }
    let text = fold(&chars.iter().map(|&(c, _)| if c == '/' { '\\' } else { c }).collect::<String>());
    if text.is_empty() {
        return Err(Bad::Unfinished);
    }
    let glob = chars.iter().any(|&(c, quoted)| !quoted && matches!(c, '*' | '?'));
    Ok(match (text.contains('\\'), glob) {
        (false, false) => Cond::Name(text),
        (false, true) => Cond::NameGlob(text.chars().collect()),
        (true, false) => Cond::Path(text),
        (true, true) => Cond::PathGlob(text.chars().collect()),
    })
}

/// Strips a leading comparison operator.
fn comparison(value: &str) -> (&str, &str) {
    let len = [">=", "<=", ">", "<"].iter().find(|op| value.starts_with(**op)).map_or(0, |op| op.len());
    value.split_at(len)
}

fn size(value: &str) -> Result<Cond, Bad> {
    if let Some((from, to)) = value.split_once("..") {
        if to.is_empty() {
            return Err(Bad::Unfinished);
        }
        return Ok(Cond::Size(if from.is_empty() { 0 } else { bytes(from)? }, bytes(to)?));
    }
    let (op, amount) = comparison(value);
    if amount.is_empty() {
        return Err(Bad::Unfinished);
    }
    let amount = bytes(amount)?;
    Ok(match op {
        ">" => Cond::Size(amount.saturating_add(1), u64::MAX),
        ">=" => Cond::Size(amount, u64::MAX),
        "<=" => Cond::Size(0, amount),
        // Nothing is smaller than 0: range (1, 0) is empty.
        "<" => amount.checked_sub(1).map_or(Cond::Size(1, 0), |to| Cond::Size(0, to)),
        // Files rarely match an exact byte size, so treat this as a missing comparison operator.
        _ => return Err(Bad::Wrong),
    })
}

fn bytes(text: &str) -> Result<u64, Bad> {
    let digits = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
    let (number, unit) = text.split_at(digits);
    let power = match unit {
        "" | "b" => 0,
        "k" | "kb" => 1,
        "m" | "mb" => 2,
        "g" | "gb" => 3,
        "t" | "tb" => 4,
        _ => return Err(Bad::Wrong),
    };
    let number: f64 = number.parse().map_err(|_| Bad::Wrong)?;
    Ok((number * 1024f64.powi(power)).round() as u64)
}

fn modified(value: &str, now_ms: i64) -> Result<Cond, Bad> {
    if let Some((from, to)) = value.split_once("..") {
        if to.is_empty() {
            return Err(Bad::Unfinished);
        }
        let from = if from.is_empty() { i64::MIN } else { period(from, now_ms)?.0 };
        return Ok(Cond::Modified(from, period(to, now_ms)?.1));
    }
    // `2026-01-01.` will become `2026-01-01..`.
    if let Some(from) = value.strip_suffix('.') {
        period(from, now_ms)?;
        return Err(Bad::Unfinished);
    }
    let (op, when) = comparison(value);
    if when.is_empty() {
        return Err(Bad::Unfinished);
    }
    if let Some(ago) = age(when) {
        // For ages, compare age: `>7days` means modified more than 7 days ago.
        let since = now_ms.saturating_sub(ago);
        return Ok(match op {
            ">" | ">=" => Cond::Modified(i64::MIN, since),
            _ => Cond::Modified(since, i64::MAX),
        });
    }
    let (start, end) = period(when, now_ms)?;
    Ok(match op {
        ">" => Cond::Modified(end, i64::MAX),
        ">=" => Cond::Modified(start, i64::MAX),
        "<" => Cond::Modified(i64::MIN, start),
        "<=" => Cond::Modified(i64::MIN, end),
        _ => Cond::Modified(start, end),
    })
}

/// `7days`, `1year`…
fn age(text: &str) -> Option<i64> {
    let digits = text.find(|c: char| !c.is_ascii_digit())?;
    let count: i64 = text[..digits].parse().ok()?;
    let days = match text[digits..].trim_end_matches('s') {
        "day" => 1,
        "week" => 7,
        "month" => 30,
        "year" => 365,
        _ => return None,
    };
    Some(count.saturating_mul(days * DAY_MS))
}

/// Time range for `today`, `yesterday`, `2026`, `2026-12`, `2026-12-25`: start, and just past end.
fn period(text: &str, now_ms: i64) -> Result<(i64, i64), Bad> {
    let midnight = |y, m, d| local_midnight_ms(y, m, d).ok_or(Bad::Wrong);
    let day = |ms| {
        let (y, m, d) = local_date(ms);
        midnight(y, m, d)
    };
    // Midday tomorrow is always 36 hours from start of day, even across DST transitions.
    let next_day = |start| day(start + DAY_MS * 3 / 2);
    match text {
        "today" => {
            let start = day(now_ms)?;
            return Ok((start, next_day(start)?));
        }
        "yesterday" => {
            let end = day(now_ms)?;
            return Ok((day(end - DAY_MS / 2)?, end));
        }
        _ if "today".starts_with(text) || "yesterday".starts_with(text) => return Err(Bad::Unfinished),
        _ => {}
    }
    let parts: Vec<&str> = text.split('-').collect();
    if !text.starts_with(|c: char| c.is_ascii_digit()) || parts.len() > 3 {
        return Err(Bad::Wrong);
    }
    // `7d` will become `7days`.
    let letters = text.trim_start_matches(|c: char| c.is_ascii_digit());
    if !letters.is_empty() && ["days", "weeks", "months", "years"].iter().any(|unit| unit.starts_with(letters)) {
        return Err(if age(text).is_some() { Bad::Wrong } else { Bad::Unfinished });
    }
    let mut numbers = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        let short = if at == 0 { part.len() < 4 } else { matches!(*part, "" | "0") };
        if !part.chars().all(|c| c.is_ascii_digit()) || part.len() > if at == 0 { 4 } else { 2 } {
            return Err(Bad::Wrong);
        }
        if short {
            return Err(if at + 1 == parts.len() { Bad::Unfinished } else { Bad::Wrong });
        }
        numbers.push(part.parse::<u32>().map_err(|_| Bad::Wrong)?);
    }
    let year = numbers[0] as i32;
    Ok(match numbers[1..] {
        [] => (midnight(year, 1, 1)?, midnight(year + 1, 1, 1)?),
        [month] if month < 12 => (midnight(year, month, 1)?, midnight(year, month + 1, 1)?),
        [month] => (midnight(year, month, 1)?, midnight(year + 1, 1, 1)?),
        [month, day, ..] => {
            let start = midnight(year, month, day)?;
            (start, next_day(start)?)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000_000;

    fn at(query: &str, modified_ms: i64) -> bool {
        let item = Item { name: "a", path: &String::new, size: 1, modified_ms, folder: false };
        Query::parse(query, NOW).unwrap_or_else(|e| panic!("{query}: {}", e.message)).matches(&item)
    }

    /// Matches from `start` up to just before `end`.
    fn covers(query: &str, start: i64, end: i64) {
        let edges = [start - 1, start, end - 1, end].map(|ms| at(query, ms));
        assert_eq!(edges, [false, true, true, false], "{query}");
    }

    #[test]
    fn dates_use_local_days() {
        let midnight = |y, m, d| local_midnight_ms(y, m, d).unwrap();
        let (y, m, d) = local_date(NOW);
        let today = midnight(y, m, d);
        assert!(today <= NOW && NOW < today + DAY_MS * 25 / 24);
        assert_eq!(local_date(today), (y, m, d));
        assert_eq!(local_midnight_ms(2026, 2, 30), None);

        assert!(at("dm:today", today) && !at("dm:today", today - 1) && at("dm:today", NOW));
        assert!(at("dm:yesterday", today - 1) && !at("dm:yesterday", today));
        covers("dm:2026", midnight(2026, 1, 1), midnight(2027, 1, 1));
        covers("dm:2026-12", midnight(2026, 12, 1), midnight(2027, 1, 1));
        covers("dm:2026-2", midnight(2026, 2, 1), midnight(2026, 3, 1));
        covers("dm:2026-12-31", midnight(2026, 12, 31), midnight(2027, 1, 1));
        covers("dm:2026-01-01..2026-01-15", midnight(2026, 1, 1), midnight(2026, 1, 16));
        let after = midnight(2026, 1, 16);
        assert!(at("dm:>2026-01-15", after) && !at("dm:>2026-01-15", after - 1));
        let from = midnight(2026, 1, 15);
        assert!(at("dm:>=2026-01-15", from) && !at("dm:>=2026-01-15", from - 1));
        assert!(at("dm:<2026-01-15", from - 1) && !at("dm:<2026-01-15", from));
        assert!(at("dm:<=2026-01-15", after - 1) && !at("dm:<=2026-01-15", after));
    }
}
