use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

use crate::error::{ErrorCode, SfeError};
use crate::settings::UserCommand;
pub use crate::theme::Issue;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub api: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub entry: String,
    pub extensions: Vec<String>,
    pub max_bytes: u64,
    /// Suggested command. The app never runs it automatically: the user reviews and adds it to their
    /// commands.
    pub commands: Vec<UserCommand>,
    /// Page that compares two files or two folders.
    pub compare: Option<ComparePage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparePage {
    pub entry: String,
    /// Leading bytes the page may read from each file.
    pub max_bytes: u64,
}

pub struct Asset {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

const MAX_BYTES: u64 = 536_870_912;

fn issue(path: &str, message: impl Into<String>) -> Issue {
    Issue { path: path.into(), message: message.into() }
}

fn is_id(id: &str) -> bool {
    (2..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// File `rel` inside `dir`. Rejects `..`, absolute paths, drive prefixes, ADS streams, and escapes
/// through junctions or symlinks.
fn resolve(dir: &Path, rel: &str) -> Option<PathBuf> {
    if rel.split(['/', '\\']).any(|part| matches!(part, "" | "." | "..") || part.contains(':')) {
        return None;
    }
    let base = dir.canonicalize().ok()?;
    let target = base.join(rel.replace('/', "\\")).canonicalize().ok()?;
    (target.starts_with(&base) && target.is_file()).then_some(target)
}

/// Read and validate `manifest.json`, returning all errors at once.
pub fn check_extension(dir: &Path) -> Result<Manifest, Vec<Issue>> {
    let json = std::fs::read_to_string(dir.join("manifest.json"))
        .map_err(|_| vec![issue("manifest.json", "Không đọc được file này.")])?;
    let root: Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|e| {
        let message = format!("Không phải JSON hợp lệ (dòng {}, cột {}).", e.line(), e.column());
        vec![issue("manifest.json", message)]
    })?;
    let mut issues = Vec::new();

    if root["api"].as_u64() != Some(1) {
        issues.push(issue("api", "Phải là 1."));
    }
    let id = root["id"].as_str().unwrap_or_default();
    if !is_id(id) {
        issues.push(issue("id", "Cần 2 đến 40 ký tự gồm chữ thường không dấu, số hoặc \"-\"."));
    } else if dir.file_name().is_none_or(|folder| folder != id) {
        issues.push(issue("id", "Phải trùng với tên thư mục."));
    }
    let name = root["name"].as_str().unwrap_or_default().trim();
    if name.is_empty() {
        issues.push(issue("name", "Cần tên hiển thị."));
    }
    let version = root["version"].as_str().unwrap_or_default();
    if version.is_empty() {
        issues.push(issue("version", "Cần số phiên bản, ví dụ \"1.0.0\"."));
    }
    let commands = commands(&root["commands"], &mut issues);
    let compare = compare_page(dir, &root["compare"], &mut issues);
    // Extensions that only suggest commands or compare do not need a viewer.
    let viewer = (commands.is_empty() && root["compare"].is_null()) || ["entry", "extensions", "maxBytes"].iter().any(|key| !root[*key].is_null());
    let entry = root["entry"].as_str().unwrap_or_default();
    if viewer && resolve(dir, entry).is_none() {
        issues.push(issue("entry", "Cần tên một file HTML có trong thư mục extension."));
    }
    let extensions: Vec<String> = root["extensions"]
        .as_array()
        .map(|list| list.iter().filter_map(|v| Some(v.as_str()?.to_string())).collect())
        .unwrap_or_default();
    let listed = root["extensions"].as_array().map_or(0, Vec::len);
    if viewer && (listed == 0 || extensions.len() != listed || extensions.iter().any(|e| e.is_empty() || e.contains('.') || e.to_lowercase() != *e)) {
        issues.push(issue("extensions", "Cần danh sách đuôi file viết thường, không có dấu chấm, ví dụ [\"txt\"]."));
    }
    let max_bytes = root["maxBytes"].as_u64().unwrap_or(0);
    if viewer && !(1..=MAX_BYTES).contains(&max_bytes) {
        issues.push(issue("maxBytes", "Cần số từ 1 đến 536870912."));
    }

    if !issues.is_empty() {
        return Err(issues);
    }
    Ok(Manifest { api: 1, id: id.into(), name: name.into(), version: version.into(), entry: entry.into(), extensions, max_bytes, commands, compare })
}

/// `compare` section: the page and how much of each file it may read.
fn compare_page(dir: &Path, value: &Value, issues: &mut Vec<Issue>) -> Option<ComparePage> {
    if value.is_null() {
        return None;
    }
    let entry = value["entry"].as_str().unwrap_or_default();
    if resolve(dir, entry).is_none() {
        issues.push(issue("compare.entry", "Cần tên một file HTML có trong thư mục extension."));
    }
    let max_bytes = value["maxBytes"].as_u64().unwrap_or(0);
    if !(1..=MAX_BYTES).contains(&max_bytes) {
        issues.push(issue("compare.maxBytes", "Cần số từ 1 đến 536870912."));
    }
    Some(ComparePage { entry: entry.into(), max_bytes })
}

/// `commands` section: each command has `name`, `program`, and optional `args`.
fn commands(value: &Value, issues: &mut Vec<Issue>) -> Vec<UserCommand> {
    if value.is_null() {
        return Vec::new();
    }
    let text = |v: &Value| v.as_str().unwrap_or_default().trim().to_string();
    let found: Vec<UserCommand> = value
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| UserCommand { name: text(&c["name"]), program: text(&c["program"]), args: text(&c["args"]) })
        .collect();
    if found.is_empty() || found.iter().any(|c| c.name.is_empty() || c.program.is_empty()) {
        issues.push(issue("commands", "Cần danh sách lệnh, mỗi lệnh có \"name\" và \"program\"."));
    }
    found
}

/// Built-in extensions folder: next to the executable, or in the source tree for local builds.
pub fn builtin_dir(exe: &Path) -> PathBuf {
    let beside = exe.with_file_name("extensions");
    if beside.is_dir() { beside } else { PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../extensions")) }
}

fn taken(id: &str) -> Vec<Issue> {
    vec![issue("id", format!("Mã \"{id}\" đã được extension có sẵn dùng."))]
}

/// Like `check_extension`, plus the load-time check: must not collide with a built-in extension
/// ID.
pub fn check_install(dir: &Path, builtin: &Path) -> Result<Manifest, Vec<Issue>> {
    let manifest = check_extension(dir)?;
    let shipped = builtin.join(&manifest.id);
    if shipped.is_dir() && dir.canonicalize().ok() != shipped.canonicalize().ok() {
        return Err(taken(&manifest.id));
    }
    Ok(manifest)
}

struct Installed {
    manifest: Manifest,
    dir: PathBuf,
}

pub struct ExtensionStore {
    /// User extensions first, built-in second; sorted by `id` within each group.
    installed: Vec<Installed>,
    sdk: PathBuf,
    problems: Vec<(PathBuf, Vec<Issue>)>,
}

/// Subfolders in name order; names starting with "_" are shared libraries.
fn folders(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new() };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.is_dir() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('_')))
        .collect();
    dirs.sort();
    dirs
}

impl ExtensionStore {
    /// A broken extension does not affect other extensions.
    pub fn load(builtin: &Path, user: &Path) -> Self {
        let mut problems = Vec::new();
        let mut read = |root: &Path, shipped: &[Installed]| {
            let mut found = Vec::new();
            for dir in folders(root) {
                match check_extension(&dir) {
                    Ok(manifest) if shipped.iter().any(|t: &Installed| t.manifest.id == manifest.id) => {
                        problems.push((dir, taken(&manifest.id)));
                    }
                    Ok(manifest) => found.push(Installed { manifest, dir }),
                    Err(issues) => problems.push((dir, issues)),
                }
            }
            found
        };
        let shipped = read(builtin, &[]);
        let mut installed = read(user, &shipped);
        installed.extend(shipped);
        Self { installed, sdk: builtin.join("_sdk"), problems }
    }

    pub fn viewer_for(&self, ext: &str) -> Option<&Manifest> {
        let ext = ext.to_lowercase();
        self.installed.iter().map(|i| &i.manifest).find(|m| m.extensions.contains(&ext))
    }

    /// Extension that compares two items; the user's own comes before the built-in one.
    pub fn comparer(&self) -> Option<&Manifest> {
        self.installed.iter().map(|i| &i.manifest).find(|m| m.compare.is_some())
    }

    /// File belonging to extension `id` (or `_sdk`), never escaping that folder.
    pub fn asset(&self, id: &str, rel: &str) -> Result<Asset, SfeError> {
        let missing = || SfeError::new(ErrorCode::NotFound, "Extension không có file này.");
        let dir = match id {
            "_sdk" => &self.sdk,
            _ => &self.installed.iter().find(|i| i.manifest.id == id).ok_or_else(missing)?.dir,
        };
        let path = resolve(dir, rel).ok_or_else(missing)?;
        let bytes = std::fs::read(&path).map_err(|e| SfeError::from_io(&e))?;
        Ok(Asset { bytes, mime: mime(&path) })
    }

    /// Commands suggested by extensions, prefixed with the extension name.
    pub fn commands(&self) -> Vec<UserCommand> {
        self.installed
            .iter()
            .flat_map(|i| i.manifest.commands.iter().map(|c| UserCommand { name: format!("{}: {}", i.manifest.name, c.name), ..c.clone() }))
            .collect()
    }

    pub fn problems(&self) -> &[(PathBuf, Vec<Issue>)] {
        &self.problems
    }
}

fn mime(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// JSON Schema for `manifest.json`. Matching folder name and verifying `entry` exists can only be
/// checked by `sfe ext check`.
pub fn schema() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "SavvyFolder viewer manifest",
        "type": "object",
        "required": ["api", "id", "name", "version"],
        "anyOf": [{ "required": ["entry", "extensions", "maxBytes"] }, { "required": ["commands"] }, { "required": ["compare"] }],
        "properties": {
            "api": { "const": 1 },
            "id": { "type": "string", "pattern": "^[a-z0-9-]{2,40}$" },
            "name": { "type": "string", "minLength": 1 },
            "version": { "type": "string", "minLength": 1 },
            "entry": { "type": "string", "minLength": 1 },
            "extensions": { "type": "array", "minItems": 1, "items": { "type": "string", "pattern": "^[^.A-Z]+$" } },
            "maxBytes": { "type": "integer", "minimum": 1, "maximum": MAX_BYTES },
            "compare": {
                "type": "object",
                "required": ["entry", "maxBytes"],
                "properties": { "entry": { "type": "string", "minLength": 1 }, "maxBytes": { "type": "integer", "minimum": 1, "maximum": MAX_BYTES } }
            },
            "commands": {
                "type": "array",
                "minItems": 1,
                "items": {
                    "type": "object",
                    "required": ["name", "program"],
                    "properties": { "name": { "type": "string", "minLength": 1 }, "program": { "type": "string", "minLength": 1 }, "args": { "type": "string" } }
                }
            }
        }
    })
}
