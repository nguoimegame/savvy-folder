use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{ErrorCode, SfeError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: String,
    pub ai: AiSettings,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AiSettings {
    pub enabled: bool,
    pub roots: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: "system".into(), ai: AiSettings::default() }
    }
}

/// Thư mục dữ liệu của app. `SFE_DATA_DIR` cho phép test và bản chạy thử dùng chỗ khác.
pub fn data_dir() -> PathBuf {
    match std::env::var_os("SFE_DATA_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("SmartFileExplorer"),
    }
}

/// File hỏng được giữ lại thành `settings.broken.json` để người dùng xem, rồi dùng mặc định.
pub fn load_settings(dir: &Path) -> Settings {
    let path = dir.join("settings.json");
    let Ok(bytes) = std::fs::read(&path) else { return Settings::default() };
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    serde_json::from_slice(text).unwrap_or_else(|_| {
        let _ = std::fs::rename(&path, dir.join("settings.broken.json"));
        Settings::default()
    })
}

/// Ghi ra file tạm rồi đổi tên, để mất điện giữa chừng không làm hỏng file cũ.
pub fn save_settings(dir: &Path, settings: &Settings) -> Result<(), SfeError> {
    std::fs::create_dir_all(dir).map_err(|e| SfeError::from_io(&e))?;
    let json = serde_json::to_vec_pretty(settings).map_err(|e| SfeError::new(ErrorCode::Io, e.to_string()))?;
    let temp = dir.join(format!("settings.json.{}.tmp", std::process::id()));
    std::fs::write(&temp, json).map_err(|e| SfeError::from_io(&e))?;
    std::fs::rename(&temp, dir.join("settings.json")).map_err(|e| SfeError::from_io(&e))
}
