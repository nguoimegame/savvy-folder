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
    /// Thư mục ghim vào cột trái, theo thứ tự ghim.
    pub pins: Vec<PathBuf>,
    /// File đánh dấu Yêu thích, theo thứ tự thêm.
    pub favorites: Vec<PathBuf>,
    pub model: ModelSettings,
    pub index: IndexSettings,
    /// Luật tự sắp xếp, theo thứ tự ưu tiên.
    pub rules: Vec<SortRule>,
    /// Nhãn màu theo đường dẫn viết thường.
    pub labels: std::collections::BTreeMap<String, String>,
    /// Mã file của từng mục có nhãn, để nhãn theo file khi nó bị đổi tên ngoài app.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub label_ids: std::collections::BTreeMap<String, String>,
    /// Lệnh người dùng tự đặt.
    pub commands: Vec<UserCommand>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AiSettings {
    pub enabled: bool,
    pub roots: Vec<PathBuf>,
}

/// Thư mục app đọc trước ở nền, để tìm chữ trong ảnh và tìm theo nghĩa có kết quả ngay.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct IndexSettings {
    pub enabled: bool,
    pub roots: Vec<PathBuf>,
}

/// Máy chủ model chạy trên máy này (LM Studio, Ollama), dùng khi người dùng bật.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelSettings {
    pub enabled: bool,
    pub port: u16,
    /// Tên model embedding, cho tìm theo nghĩa.
    pub embed: String,
    /// Tên model chat, cho tóm tắt.
    pub chat: String,
}

impl Default for ModelSettings {
    fn default() -> Self {
        // Cổng mặc định của LM Studio.
        Self { enabled: false, port: 1234, embed: String::new(), chat: String::new() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UserCommand {
    pub name: String,
    pub program: String,
    /// Tham số, có `{path}`, `{paths}`, `{dir}`.
    pub args: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: "system".into(), ai: AiSettings::default(), pins: Vec::new(), favorites: Vec::new(), model: ModelSettings::default(), index: IndexSettings::default(), rules: Vec::new(), labels: Default::default(), label_ids: Default::default(), commands: Vec::new() }
    }
}

/// Thư mục dữ liệu của app. `SFE_DATA_DIR` cho phép test và bản chạy thử dùng chỗ khác.
pub fn data_dir() -> PathBuf {
    match std::env::var_os("SFE_DATA_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("SavvyFolder"),
    }
}

/// Chỉ đọc, không đụng vào đĩa. Chưa có file thì là mặc định; không đọc được hay sai định
/// dạng (`Invalid`) là lỗi, để không ai ghi đè lên cài đặt thật bằng mặc định.
pub fn read_settings(dir: &Path) -> Result<Settings, SfeError> {
    // Thiếu APPDATA thì đường dẫn thành tương đối: không được tin file nằm ở thư mục hiện hành.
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

/// Bản hỏng mới nhất đã được giữ lại, nếu có.
pub fn broken_copy(dir: &Path) -> Option<PathBuf> {
    (1..).map(|n| dir.join(backup_name(n))).take_while(|p| p.exists()).last()
}

/// Một lần chỉ một nơi sửa file, để hai lần lưu không chen nhau.
static WRITING: Mutex<()> = Mutex::new(());

/// Đọc dưới khóa; file sai định dạng được chuyển sang tên chưa dùng rồi thay bằng mặc định.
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

/// Cài đặt để app dùng: hỏng hay không đọc được thì dùng mặc định, bản hỏng được giữ lại.
pub fn load_settings(dir: &Path) -> Settings {
    let _guard = lock(&WRITING);
    take(dir).unwrap_or_default()
}

/// Đọc, sửa, ghi. Không đọc được file cũ hay không giữ lại được bản hỏng thì không ghi.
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

/// Ghi ra file tạm rồi đổi tên, để mất điện giữa chừng không làm hỏng file cũ.
pub fn save_settings(dir: &Path, settings: &Settings) -> Result<(), SfeError> {
    std::fs::create_dir_all(dir).map_err(|e| SfeError::from_io(&e))?;
    let json = serde_json::to_vec_pretty(settings).map_err(|e| SfeError::new(ErrorCode::Io, e.to_string()))?;
    let temp = dir.join(format!("settings.json.{}.tmp", std::process::id()));
    std::fs::write(&temp, json).map_err(|e| SfeError::from_io(&e))?;
    std::fs::rename(&temp, dir.join("settings.json")).map_err(|e| SfeError::from_io(&e))
}
