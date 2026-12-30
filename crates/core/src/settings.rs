use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::error::{ErrorCode, SfeError};
use crate::rules::SortRule;
use crate::sync::lock;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: String,
    pub ai: AiSettings,
    /// Folders pinned to the sidebar, in pinned order.
    pub pins: Vec<PathBuf>,
    /// Files marked as Favorites, in the order added.
    pub favorites: Vec<PathBuf>,
    pub model: ModelSettings,
    pub index: IndexSettings,
    /// Sorting rules, in priority order.
    pub rules: Vec<SortRule>,
    /// Color labels keyed by lowercase path.
    pub labels: std::collections::BTreeMap<String, String>,
    /// File ID of each labeled item, so labels follow files renamed outside the app.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub label_ids: std::collections::BTreeMap<String, String>,
    /// User-defined custom commands.
    pub commands: Vec<UserCommand>,
    /// Programs kept in efficiency mode while in the background.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sleepers: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AiSettings {
    pub enabled: bool,
    pub roots: Vec<PathBuf>,
}

/// Folders pre-indexed in the background so image OCR and semantic search return immediately.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct IndexSettings {
    pub enabled: bool,
    pub roots: Vec<PathBuf>,
}

/// Local model server running on this PC (LM Studio, Ollama), used when enabled by the user.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelSettings {
    pub enabled: bool,
    pub port: u16,
    /// Embedding model name, for semantic search.
    pub embed: String,
    /// Chat model name, for summarization.
    pub chat: String,
}

impl Default for ModelSettings {
    fn default() -> Self {
        // Default LM Studio port.
        Self { enabled: false, port: 1234, embed: String::new(), chat: String::new() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UserCommand {
    pub name: String,
    pub program: String,
    /// Arguments, supporting `{path}`, `{paths}`, `{dir}`.
    pub args: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: "system".into(), ai: AiSettings::default(), pins: Vec::new(), favorites: Vec::new(), model: ModelSettings::default(), index: IndexSettings::default(), rules: Vec::new(), labels: Default::default(), label_ids: Default::default(), commands: Vec::new(), sleepers: Vec::new() }
    }
}

/// App data directory. `SFE_DATA_DIR` lets tests and preview builds use a different location.
pub fn data_dir() -> PathBuf {
    match std::env::var_os("SFE_DATA_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("SavvyFolder"),
    }
}

/// Read-only, never writes to disk. Missing file returns defaults; unreadable or malformed
/// (`Invalid`) is an error so nobody overwrites real settings with defaults.
pub fn read_settings(dir: &Path) -> Result<Settings, SfeError> {
    // Without APPDATA, the path becomes relative: never trust a file in the current directory.
    if !dir.is_absolute() {
        return Err(SfeError::new(ErrorCode::Io, "Không xác định được thư mục dữ liệu của app."));
    }
    let bytes = match std::fs::read(dir.join("settings.json")) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(e) => return Err(SfeError::from_io(&e)),
    };
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    serde_json::from_slice(text).map_err(|_| SfeError::new(ErrorCode::Invalid, "settings.json không đúng định dạng."))
}

fn backup_name(n: u32) -> String {
    match n {
        1 => "settings.broken.json".into(),
        n => format!("settings.broken-{n}.json"),
    }
}

/// Most recent corrupted settings file that was backed up, if any.
pub fn broken_copy(dir: &Path) -> Option<PathBuf> {
    (1..).map(|n| dir.join(backup_name(n))).take_while(|p| p.exists()).last()
}

/// Only one writer modifies the file at a time so concurrent saves do not race.
static WRITING: Mutex<()> = Mutex::new(());

/// Reads under lock; a malformed file is moved to an unused name and replaced with defaults.
fn take(dir: &Path) -> Result<Settings, SfeError> {
    match read_settings(dir) {
        Err(e) if e.code == ErrorCode::Invalid => {
            let free = (1..).map(|n| dir.join(backup_name(n))).find(|p| !p.exists()).expect("còn tên trống");
            std::fs::rename(dir.join("settings.json"), free).map_err(|e| SfeError::from_io(&e))?;
            Ok(Settings::default())
        }
        other => other,
    }
}

/// Settings for app use: falls back to defaults if corrupted or unreadable, keeping the corrupted
/// copy.
pub fn load_settings(dir: &Path) -> Settings {
    let _guard = lock(&WRITING);
    take(dir).unwrap_or_default()
}

/// Read, modify, write. Refuses to write if the old file cannot be read or the corrupted copy
/// cannot be backed up.
pub fn update_settings(
    dir: &Path,
    change: impl FnOnce(&mut Settings) -> Result<(), SfeError>,
) -> Result<Settings, SfeError> {
    let _guard = lock(&WRITING);
    let mut settings = take(dir)?;
    change(&mut settings)?;
    save_settings(dir, &settings)?;
    Ok(settings)
}

/// Writes to a temporary file then renames, so power loss mid-write cannot corrupt the old file.
pub fn save_settings(dir: &Path, settings: &Settings) -> Result<(), SfeError> {
    std::fs::create_dir_all(dir).map_err(|e| SfeError::from_io(&e))?;
    let json = serde_json::to_vec_pretty(settings).map_err(|e| SfeError::new(ErrorCode::Io, e.to_string()))?;
    let temp = dir.join(format!("settings.json.{}.tmp", std::process::id()));
    std::fs::write(&temp, json).map_err(|e| SfeError::from_io(&e))?;
    std::fs::rename(&temp, dir.join("settings.json")).map_err(|e| SfeError::from_io(&e))
}
