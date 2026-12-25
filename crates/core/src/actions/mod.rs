//! Các hành động chỉ đọc của giai đoạn 1. Mỗi hành động một file.

pub mod file_info;
pub mod find_by_name;
pub mod list_folder;
pub mod list_roots;
pub mod read_text;

use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::error::{ErrorCode, SfeError};
use crate::listing::{Kind, is_cloud_only};
use crate::path::plain;

/// Một file hoặc thư mục trong kết quả. `path` dùng lại được làm đầu vào.
#[derive(Serialize)]
pub(crate) struct Item {
    path: String,
    name: String,
    kind: Kind,
    size: Option<u64>,
    modified: String,
}

impl Item {
    pub(crate) fn new(path: &Path, meta: &Metadata) -> Self {
        let dir = meta.is_dir();
        Self {
            path: plain(path).to_string_lossy().into_owned(),
            name: path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned(),
            kind: if dir { Kind::Folder } else { Kind::File },
            size: (!dir).then(|| meta.file_size()),
            // FILETIME (100 ns từ năm 1601) sang mili giây Unix.
            modified: iso8601((meta.last_write_time() / 10_000) as i64 - 11_644_473_600_000),
        }
    }
}

pub(crate) fn schema<T: JsonSchema>() -> Value {
    schemars::schema_for!(T).to_value()
}

pub(crate) fn input<T: DeserializeOwned>(value: Value) -> Result<T, SfeError> {
    let value = if value.is_null() { json!({}) } else { value };
    serde_json::from_value(value).map_err(|e| SfeError::new(ErrorCode::Invalid, format!("Tham số không hợp lệ: {e}")))
}

/// ISO 8601 (UTC) từ mili giây Unix.
pub fn iso8601(ms: i64) -> String {
    let seconds = ms.div_euclid(1000);
    let (days, time) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Đổi số ngày sang năm, tháng, ngày (thuật toán civil_from_days của Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", time / 3600, time / 60 % 60, time % 60)
}

/// File chỉ có trên đám mây thì không đọc: đọc sẽ tải nó về.
pub fn refuse_cloud(attributes: u32) -> Result<(), SfeError> {
    if is_cloud_only(attributes) {
        return Err(SfeError::new(ErrorCode::CloudOnly, "File này chỉ có trên đám mây. Hãy tải về máy trước."));
    }
    Ok(())
}
