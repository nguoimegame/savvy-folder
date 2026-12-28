use std::collections::VecDeque;
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Item, input, schema};
use crate::attributes::ATTR_HIDDEN;
use crate::access::Caller;
use crate::action::{Action, ActionSpec, Risk};
use crate::error::{ErrorCode, SfeError};
use crate::path::exact;
use crate::text::fold;

const TIME_LIMIT: Duration = Duration::from_secs(10);

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Input {
    /// Absolute path of the folder to search, including its subfolders.
    root: PathBuf,
    /// Part of the name. Letter case and Vietnamese accents are ignored.
    query: String,
    /// Maximum matches to return (default 50, at most 200).
    #[serde(default = "default_limit")]
    limit: u32,
}

fn default_limit() -> u32 {
    50
}

pub struct FindByName;

impl Action for FindByName {
    fn spec(&self) -> ActionSpec {
        ActionSpec {
            id: "find_by_name",
            title: "Tìm theo tên",
            description: "Search a folder and its subfolders for files and folders whose name contains the query. Stops after 10 seconds or at the limit; stopped_early then is true.",
            risk: Risk::Read,
            input_schema: schema::<Input>(),
        }
    }

    fn run(&self, caller: &Caller, value: Value) -> Result<Value, SfeError> {
        let Input { root, query, limit } = input(value)?;
        let needle = fold(&query);
        if needle.is_empty() {
            return Err(SfeError::new(ErrorCode::Invalid, "Cần nội dung để tìm."));
        }
        let start = caller.check(&root)?;
        std::fs::read_dir(&start).map_err(|e| SfeError::from_io(&e))?;

        let limit = limit.clamp(1, 200) as usize;
        let deadline = Instant::now() + TIME_LIMIT;
        let mut items = Vec::new();
        let mut stopped_early = false;
        let mut folders = VecDeque::from([start]);
        'search: while let Some(folder) = folders.pop_front() {
            // Thư mục con không được mở thì bỏ qua.
            let Ok(entries) = std::fs::read_dir(&folder) else { continue };
            for entry in entries.flatten() {
                if Instant::now() > deadline {
                    stopped_early = true;
                    break 'search;
                }
                let Ok(meta) = entry.metadata() else { continue };
                if meta.file_attributes() & ATTR_HIDDEN != 0 {
                    continue;
                }
                if fold(&entry.file_name().to_string_lossy()).contains(&needle) {
                    items.push(Item::new(&entry.path(), &meta));
                    if items.len() == limit {
                        stopped_early = true;
                        break 'search;
                    }
                }
                // Junction và symlink không được tính là thư mục ở đây, nên không bị đi theo.
                if meta.is_dir() {
                    folders.push_back(exact(&entry.path()));
                }
            }
        }
        Ok(json!({ "items": items, "stopped_early": stopped_early }))
    }
}
