use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Item, input, schema};
use crate::access::Caller;
use crate::action::{Action, ActionSpec, Risk};
use crate::error::{ErrorCode, SfeError};
use crate::listing::{ListEvent, Listing, View};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Input {
    /// Absolute path of the folder.
    path: PathBuf,
    /// Number of entries to skip.
    #[serde(default)]
    offset: u32,
    /// Maximum entries to return (default 200, at most 500).
    #[serde(default = "default_limit")]
    limit: u32,
}

fn default_limit() -> u32 {
    200
}

pub struct ListFolder;

impl Action for ListFolder {
    fn spec(&self) -> ActionSpec {
        ActionSpec {
            id: "list_folder",
            title: "Liệt kê thư mục",
            description: "List the files and folders directly inside a folder, folders first, by name. Hidden items are left out. Page with offset and limit.",
            risk: Risk::Read,
            input_schema: schema::<Input>(),
        }
    }

    fn run(&self, caller: &Caller, value: Value) -> Result<Value, SfeError> {
        let Input { path, offset, limit } = input(value)?;
        let dir = caller.check(&path)?;
        let (tx, rx) = mpsc::channel();
        let listing = Listing::open(&dir, View::default(), move |event| {
            let _ = tx.send(event);
        });
        loop {
            match rx.recv_timeout(Duration::from_secs(30)) {
                Ok(ListEvent::Progress { .. } | ListEvent::Changed { .. }) => {}
                Ok(ListEvent::Done { .. }) => break,
                Ok(ListEvent::Failed { error }) => return Err(error),
                Err(_) => {
                    listing.cancel();
                    return Err(SfeError::new(ErrorCode::Io, "Đọc thư mục quá lâu."));
                }
            }
        }
        let page = listing.page(offset, limit);
        let items: Vec<Item> = page
            .rows
            .iter()
            .filter_map(|row| {
                let path = listing.path_of(row.id)?;
                // Metadata for the item itself, without following links outside.
                let meta = path.symlink_metadata().ok()?;
                Some(Item::new(&path, &meta))
            })
            .collect();
        Ok(json!({ "total": page.total, "items": items }))
    }
}
