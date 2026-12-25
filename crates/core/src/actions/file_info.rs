use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Item, input, schema};
use crate::access::Caller;
use crate::action::{Action, ActionSpec, Risk};
use crate::error::SfeError;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Input {
    /// Absolute path of a file or folder.
    path: PathBuf,
}

pub struct FileInfo;

impl Action for FileInfo {
    fn spec(&self) -> ActionSpec {
        ActionSpec {
            id: "file_info",
            title: "Thông tin file",
            description: "Get the name, kind, size in bytes and last modified time of one file or folder.",
            risk: Risk::Read,
            input_schema: schema::<Input>(),
        }
    }

    fn run(&self, caller: &Caller, value: Value) -> Result<Value, SfeError> {
        let Input { path } = input(value)?;
        let real = caller.check(&path)?;
        let meta = real.metadata().map_err(|e| SfeError::from_io(&e))?;
        Ok(json!(Item::new(&real, &meta)))
    }
}
