//! A theme is a JSON file with exactly 18 colors. No CSS is accepted, so third-party themes
//! cannot inject anything into the UI.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

pub const TOKENS: [&str; 18] = [
    "bg", "panel", "surface", "ink", "mute", "line", "hover", "sel", "acc", "onacc", "folder", "doc", "img", "vid",
    "sheet", "app", "mark", "shadow",
];

/// Foreground/background pairs that must have enough contrast to be readable.
const PAIRS: [(&str, &str); 6] = [
    ("ink", "surface"),
    ("ink", "panel"),
    ("ink", "sel"),
    ("mute", "surface"),
    ("mute", "panel"),
    ("onacc", "acc"),
];

/// Built-in themes, in the order shown in Settings. New IDs use the `savvy-` prefix to avoid
/// colliding with user-authored themes.
const BUILTIN: [&str; 12] = [
    include_str!("../../../themes/light.json"),
    include_str!("../../../themes/dark.json"),
    include_str!("../../../themes/paper.json"),
    include_str!("../../../themes/sea.json"),
    include_str!("../../../themes/blossom.json"),
    include_str!("../../../themes/midnight.json"),
    include_str!("../../../themes/charcoal.json"),
    include_str!("../../../themes/violet.json"),
    include_str!("../../../themes/spring.json"),
    include_str!("../../../themes/summer.json"),
    include_str!("../../../themes/autumn.json"),
    include_str!("../../../themes/winter.json"),
];

fn builtin() -> impl Iterator<Item = Theme> {
    BUILTIN.into_iter().filter_map(|json| parse_theme(json).ok())
}

#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub appearance: Appearance,
    pub tokens: BTreeMap<String, String>,
}

pub struct ThemeSet {
    pub themes: Vec<Theme>,
    pub problems: Vec<(PathBuf, Vec<Issue>)>,
}

fn issue(path: impl Into<String>, message: impl Into<String>) -> Issue {
    Issue { path: path.into(), message: message.into() }
}

/// Parses `#rrggbb` or `#rrggbbaa` into [r, g, b, a] in the range 0..1.
fn color(text: &str) -> Option<[f64; 4]> {
    let hex = text.strip_prefix('#')?;
    if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [1.0; 4];
    for (i, part) in out.iter_mut().take(hex.len() / 2).enumerate() {
        *part = f64::from(u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?) / 255.0;
    }
    Some(out)
}

fn over(top: [f64; 4], bottom: [f64; 4]) -> [f64; 4] {
    let mix = |i: usize| top[i] * top[3] + bottom[i] * (1.0 - top[3]);
    [mix(0), mix(1), mix(2), 1.0]
}

/// WCAG contrast ratio.
fn contrast(a: [f64; 4], b: [f64; 4]) -> f64 {
    let luminance = |c: [f64; 4]| {
        let linear = |v: f64| if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2])
    };
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Returns all errors at once so theme authors can fix them in one pass.
pub fn parse_theme(json: &str) -> Result<Theme, Vec<Issue>> {
    let root: Value = serde_json::from_str(json.trim_start_matches('\u{feff}'))
        .map_err(|e| vec![issue("", format!("Không phải JSON hợp lệ (dòng {}, cột {}).", e.line(), e.column()))])?;
    let mut issues = Vec::new();

    let id = root["id"].as_str().unwrap_or_default();
    if id.is_empty() || id == "system" || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        issues.push(issue("id", "Cần một mã gồm chữ không dấu, số, \"-\" hoặc \"_\" (khác \"system\")."));
    }
    let name = root["name"].as_str().unwrap_or_default().trim();
    if name.is_empty() {
        issues.push(issue("name", "Cần tên hiển thị."));
    }
    let appearance = match root["appearance"].as_str() {
        Some("light") => Some(Appearance::Light),
        Some("dark") => Some(Appearance::Dark),
        _ => {
            issues.push(issue("appearance", "Phải là \"light\" hoặc \"dark\"."));
            None
        }
    };

    let mut tokens = BTreeMap::new();
    let mut colors = BTreeMap::new();
    match root["tokens"].as_object() {
        None => issues.push(issue("tokens", "Thiếu danh sách màu.")),
        Some(given) => {
            for key in TOKENS {
                match given.get(key).map(|v| v.as_str().unwrap_or_default()) {
                    None => issues.push(issue(format!("tokens.{key}"), "Thiếu màu này.")),
                    Some(value) => match color(value) {
                        None => issues.push(issue(format!("tokens.{key}"), "Màu phải có dạng #rrggbb hoặc #rrggbbaa.")),
                        Some(rgba) => {
                            tokens.insert(key.to_string(), value.to_string());
                            colors.insert(key, rgba);
                        }
                    },
                }
            }
            for key in given.keys().filter(|k| !TOKENS.contains(&k.as_str())) {
                issues.push(issue(format!("tokens.{key}"), "Không có màu nào tên như vậy."));
            }
        }
    }

    // Semi-transparent backgrounds are blended over `bg`; semi-transparent text is blended over its
    // background.
    let base = if appearance == Some(Appearance::Dark) { [0.0, 0.0, 0.0, 1.0] } else { [1.0; 4] };
    let base = colors.get("bg").map_or(base, |&bg| over(bg, base));
    for (front, back) in PAIRS {
        let (Some(&f), Some(&b)) = (colors.get(front), colors.get(back)) else { continue };
        let back_color = over(b, base);
        let ratio = contrast(over(f, back_color), back_color);
        if ratio < 4.5 {
            let message = format!("Tương phản giữa {front} và {back} là {ratio:.1}, cần ít nhất 4,5.").replacen('.', ",", 1);
            issues.push(issue(format!("tokens.{front}"), message));
        }
    }

    match appearance {
        Some(appearance) if issues.is_empty() => Ok(Theme { id: id.into(), name: name.into(), appearance, tokens }),
        _ => Err(issues),
    }
}

/// Built-in themes plus `.json` files in `user`. One broken file does not affect others.
/// Same as `parse_theme`, plus load-time validation: cannot reuse a built-in theme ID.
pub fn check_user_theme(json: &str) -> Result<Theme, Vec<Issue>> {
    let theme = parse_theme(json)?;
    let builtin = builtin().find(|t| t.id == theme.id);
    let same = |t: &Theme| serde_json::to_value(t).ok() == serde_json::to_value(&theme).ok();
    if builtin.is_some_and(|t| !same(&t)) {
        return Err(vec![issue("id", format!("Mã \"{}\" đã được theme có sẵn dùng.", theme.id))]);
    }
    Ok(theme)
}

pub fn load_themes(user: &Path) -> ThemeSet {
    let mut set = ThemeSet { themes: builtin().collect(), problems: Vec::new() };
    let Ok(entries) = std::fs::read_dir(user) else { return set };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")))
        .collect();
    files.sort();
    for file in files {
        let parsed = std::fs::read_to_string(&file)
            .map_err(|e| vec![issue("", format!("Không đọc được file: {e}"))])
            .and_then(|json| parse_theme(&json));
        match parsed {
            Ok(theme) if set.themes.iter().any(|t| t.id == theme.id) => {
                set.problems.push((file, vec![issue("id", format!("Mã \"{}\" đã có theme khác dùng.", theme.id))]));
            }
            Ok(theme) => set.themes.push(theme),
            Err(issues) => set.problems.push((file, issues)),
        }
    }
    set
}

/// JSON Schema for theme files, generated from the same color list `parse_theme` validates.
/// Cannot express contrast rules: `sfe theme check` checks that part separately.
pub fn schema() -> Value {
    let color = json!({ "type": "string", "pattern": "^#([0-9a-fA-F]{6}|[0-9a-fA-F]{8})$" });
    let tokens: serde_json::Map<String, Value> = TOKENS.iter().map(|t| (t.to_string(), color.clone())).collect();
    let reserved: Vec<String> = std::iter::once("system".to_string()).chain(builtin().map(|t| t.id)).collect();
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "SavvyFolder theme",
        "type": "object",
        "required": ["id", "name", "appearance", "tokens"],
        "properties": {
            "id": { "type": "string", "pattern": "^[A-Za-z0-9_-]+$", "not": { "enum": reserved } },
            "name": { "type": "string", "minLength": 1 },
            "appearance": { "enum": ["light", "dark"] },
            "tokens": { "type": "object", "required": TOKENS, "properties": tokens, "additionalProperties": false }
        }
    })
}
