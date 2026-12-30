//! Extractive summarization and related-file search.

use std::collections::{HashMap, HashSet};

use crate::text::fold;

/// Sentences shorter than this threshold are skipped when summarizing.
const MIN_SENTENCE_CHARS: usize = 20;
/// Overly long sentences are truncated at a character boundary at this limit.
const MAX_SENTENCE_CHARS: usize = 300;

/// Vietnamese and English stop words, accent-stripped and lowercase.
fn is_stopword(word: &str) -> bool {
    matches!(
        word,
        "about" | "all" | "also" | "an" | "and" | "any" | "are" | "as" | "at"
        | "be" | "been" | "bi" | "but" | "by"
        | "cac" | "cho" | "co" | "con" | "could" | "cua" | "cung"
        | "da" | "dang" | "day" | "de" | "den" | "did" | "do" | "does" | "duoc" | "duoi"
        | "for" | "from"
        | "gi"
        | "had" | "has" | "have" | "hay" | "he" | "her" | "him" | "his" | "hoac"
        | "if" | "in" | "into" | "is" | "it" | "its"
        | "just"
        | "khi" | "khong"
        | "la" | "lai"
        | "ma" | "minh" | "more" | "most" | "mot" | "my"
        | "nao" | "nay" | "nen" | "neu" | "nhu" | "nhung" | "no" | "not"
        | "of" | "on" | "one" | "only" | "or" | "our" | "out"
        | "phai"
        | "ra" | "rat"
        | "se" | "she" | "should" | "so" | "some" | "such"
        | "than" | "that" | "the" | "their" | "them" | "then" | "theo" | "there"
        | "these" | "they" | "thi" | "this" | "those" | "to" | "toi" | "tren" | "trong" | "tu"
        | "up" | "us"
        | "va" | "vao" | "ve" | "very" | "vi" | "voi"
        | "was" | "we" | "were" | "what" | "when" | "where" | "which" | "while" | "who"
        | "will" | "with" | "would"
        | "you" | "your"
    )
}

/// Iterate meaningful words from an accent-stripped string: at least 2 characters and not a stop
/// word.
fn content_words(folded: &str) -> impl Iterator<Item = &str> {
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().nth(1).is_some() && !is_stopword(w))
}

/// Split text into sentences on `.`, `!`, `?` followed by whitespace and on newlines.
fn split_sentences(text: &str) -> Vec<&str> {
    let mut sentences = Vec::new();
    let mut start = 0;
    let mut iter = text.char_indices().peekable();
    while let Some((idx, ch)) = iter.next() {
        if ch == '\n' || ch == '\r' {
            let piece = text[start..idx].trim();
            if !piece.is_empty() {
                sentences.push(piece);
            }
            start = idx + ch.len_utf8();
        } else if matches!(ch, '.' | '!' | '?') {
            if let Some(&(_, next_ch)) = iter.peek() {
                if next_ch.is_whitespace() {
                    let end = idx + ch.len_utf8();
                    let piece = text[start..end].trim();
                    if !piece.is_empty() {
                        sentences.push(piece);
                    }
                    start = end;
                }
            }
        }
    }
    let tail = text[start..].trim();
    if !tail.is_empty() {
        sentences.push(tail);
    }
    sentences
}

/// Truncate a string to at most `max_chars` characters on a valid UTF-8 boundary.
fn truncate_chars(s: &str, max_chars: usize) -> &str {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => &s[..idx],
        None => s,
    }
}

/// Summarize text by extracting up to `max_sentences` top sentences in original order.
pub fn summarize(text: &str, max_sentences: usize) -> Vec<String> {
    if max_sentences == 0 || text.is_empty() {
        return Vec::new();
    }

    let mut seen: HashSet<&str> = HashSet::new();
    let mut candidates: Vec<(usize, &str, &str)> = Vec::new();
    for (index, raw) in split_sentences(text).into_iter().enumerate() {
        if raw.chars().nth(MIN_SENTENCE_CHARS - 1).is_none() {
            continue;
        }
        let clipped = truncate_chars(raw, MAX_SENTENCE_CHARS);
        if seen.insert(clipped) {
            candidates.push((index, raw, clipped));
        }
    }

    if candidates.len() <= max_sentences {
        return candidates.into_iter().map(|(_, _, clipped)| clipped.to_string()).collect();
    }

    let freqs = keywords(text);
    let mut scored: Vec<(usize, &str, f32)> = candidates
        .into_iter()
        .map(|(index, raw, clipped)| {
            let folded = fold(raw);
            let mut sum = 0.0f64;
            let mut count = 0usize;
            for word in content_words(&folded) {
                if let Some(&freq) = freqs.get(word) {
                    sum += f64::from(freq);
                }
                count += 1;
            }
            let score = if count == 0 { 0.0 } else { (sum / count as f64) as f32 };
            (index, clipped, score)
        })
        .collect();

    scored.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    scored.truncate(max_sentences);
    scored.sort_by_key(|item| item.0);
    scored.into_iter().map(|(_, clipped, _)| clipped.to_string()).collect()
}

/// Relative frequencies of meaningful (accent-stripped) words in the text.
pub fn keywords(text: &str) -> HashMap<String, f32> {
    let folded = fold(text);
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut total = 0usize;
    for word in content_words(&folded) {
        if let Some(count) = counts.get_mut(word) {
            *count += 1;
        } else {
            counts.insert(word.to_string(), 1);
        }
        total += 1;
    }
    if total == 0 {
        return HashMap::new();
    }
    let denom = total as f32;
    counts.into_iter().map(|(word, count)| (word, count as f32 / denom)).collect()
}

/// Cosine similarity between two keyword maps; returns `0.0` if either is empty.
pub fn similarity(a: &HashMap<String, f32>, b: &HashMap<String, f32>) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let dot: f64 = small
        .iter()
        .filter_map(|(k, &v)| large.get(k).map(|&u| f64::from(v) * f64::from(u)))
        .sum();
    let norm_a: f64 = a.values().map(|&v| f64::from(v) * f64::from(v)).sum();
    let norm_b: f64 = b.values().map(|&v| f64::from(v) * f64::from(v)).sum();
    let denom = norm_a.sqrt() * norm_b.sqrt();
    if denom == 0.0 || !denom.is_finite() {
        return 0.0;
    }
    ((dot / denom) as f32).clamp(-1.0, 1.0)
}
