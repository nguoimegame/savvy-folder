use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{input, schema};
use crate::access::Caller;
use crate::action::{Action, ActionSpec, Risk};
use crate::error::SfeError;
use crate::path::{exact, plain};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Input {}

pub struct ListRoots;

impl Action for ListRoots {
    fn spec(&self) -> ActionSpec {
        ActionSpec {
            id: "list_roots",
            title: "Thư mục được phép",
            description: "List the folders the user has allowed you to read. Start here: every other path must be inside one of them.",
            risk: Risk::Read,
            input_schema: schema::<Input>(),
        }
    }

    fn run(&self, caller: &Caller, value: Value) -> Result<Value, SfeError> {
        let Input {} = input(value)?;
        let roots = match caller {
            Caller::Ai(settings) => settings.roots.iter().filter(|r| exact(r).is_dir()).map(|r| plain(r)).collect(),
            Caller::User => Vec::<PathBuf>::new(),
        };
        Ok(json!({ "roots": roots }))
    }
}
