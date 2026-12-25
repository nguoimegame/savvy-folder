//! Danh mục hành động: giao diện, ô lệnh và AI cùng gọi một chỗ, cùng một bước kiểm tra quyền.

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

/// Một danh mục dùng chung cho giao diện, ô lệnh và AI.
pub struct Registry {
    actions: Vec<Box<dyn Action>>,
}

impl Registry {
    pub fn standard() -> Self {
        Self {
            actions: vec![
                Box::new(actions::list_roots::ListRoots),
                Box::new(actions::list_folder::ListFolder),
                Box::new(actions::file_info::FileInfo),
                Box::new(actions::read_text::ReadText),
                Box::new(actions::find_by_name::FindByName),
            ],
        }
    }

    pub fn register(&mut self, action: Box<dyn Action>) {
        self.actions.push(action);
    }

    pub fn specs(&self) -> Vec<ActionSpec> {
        self.actions.iter().map(|a| a.spec()).collect()
    }

    pub fn run(&self, id: &str, caller: &Caller, input: Value) -> Result<Value, SfeError> {
        let action = self
            .actions
            .iter()
            .find(|a| a.spec().id == id)
            .ok_or_else(|| SfeError::new(ErrorCode::NotFound, format!("Không có hành động \"{id}\".")))?;
        if let Caller::Ai(settings) = caller {
            if !settings.enabled {
                return Err(SfeError::new(ErrorCode::Disabled, "Quyền cho AI đang tắt. Bật trong Cài đặt."));
            }
            if action.spec().risk == Risk::Change {
                return Err(SfeError::new(ErrorCode::Disabled, "AI hiện chỉ được đọc, không được thay đổi file."));
            }
        }
        action.run(caller, input)
    }
}
