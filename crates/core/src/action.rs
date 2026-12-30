//! Action catalog: UI, command palette, and AI all call the same entry point with the same
//! permission check.

use serde::Serialize;
use serde_json::Value;

use crate::access::Caller;
use crate::actions;
use crate::error::{ErrorCode, SfeError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Risk {
    Read,
    Change,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActionSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub risk: Risk,
    pub input_schema: Value,
}

pub trait Action: Send + Sync {
    fn spec(&self) -> ActionSpec;
    fn run(&self, caller: &Caller, input: Value) -> Result<Value, SfeError>;
}

/// Shared catalog for the UI, command palette, and AI.
pub struct Registry {
    actions: Vec<(ActionSpec, Box<dyn Action>)>,
}

impl Registry {
    pub fn standard() -> Self {
        let mut registry = Self { actions: Vec::new() };
        registry.register(Box::new(actions::list_roots::ListRoots));
        registry.register(Box::new(actions::list_folder::ListFolder));
        registry.register(Box::new(actions::file_info::FileInfo));
        registry.register(Box::new(actions::read_text::ReadText));
        registry.register(Box::new(actions::find_by_name::FindByName));
        registry
    }

    pub fn register(&mut self, action: Box<dyn Action>) {
        self.actions.push((action.spec(), action));
    }

    pub fn specs(&self) -> Vec<ActionSpec> {
        self.actions.iter().map(|(spec, _)| spec.clone()).collect()
    }

    pub fn run(&self, id: &str, caller: &Caller, input: Value) -> Result<Value, SfeError> {
        let (spec, action) = self
            .actions
            .iter()
            .find(|(spec, _)| spec.id == id)
            .ok_or_else(|| SfeError::new(ErrorCode::NotFound, format!("Không có hành động \"{id}\".")))?;
        if let Caller::Ai(settings) = caller {
            if !settings.enabled {
                return Err(SfeError::new(ErrorCode::Disabled, "Quyền cho AI đang tắt. Bật trong Cài đặt."));
            }
            if spec.risk == Risk::Change {
                return Err(SfeError::new(ErrorCode::Disabled, "AI hiện chỉ được đọc, không được thay đổi file."));
            }
        }
        action.run(caller, input)
    }
}
