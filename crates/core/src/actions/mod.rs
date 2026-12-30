//! Read-only actions for phase 1. One file per action.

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

use crate::attributes::is_cloud_only;
use crate::clock::unix_ms;
use crate::error::{ErrorCode, SfeError};
use crate::listing::Kind;
use crate::path::plain;

/// A file or folder in the results. `path` can be passed back as input.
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
            modified: iso8601(unix_ms(meta.last_write_time())),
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

/// ISO 8601 (UTC) from Unix milliseconds.
pub fn iso8601(ms: i64) -> String {
    let seconds = ms.div_euclid(1000);
    let (days, time) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Convert day count to year, month, day (Howard Hinnant's civil_from_days algorithm).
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

/// Do not read online-only cloud files: reading would trigger a download.
pub fn refuse_cloud(attributes: u32) -> Result<(), SfeError> {
    if is_cloud_only(attributes) {
        return Err(SfeError::new(ErrorCode::CloudOnly, "File này chỉ có trên đám mây. Hãy tải về máy trước."));
    }
    Ok(())
}
