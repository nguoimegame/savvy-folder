//! Settings page: appearance, broken extensions, and AI permissions.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::extension::ExtensionStore;
use sfe_core::path::same_place;
use sfe_core::settings::{AiSettings, broken_copy, data_dir, load_settings, update_settings};
use sfe_core::theme::{Issue, Theme, load_themes};
use tauri::State;

use crate::support::change_settings;

#[derive(Serialize)]
pub struct Problem {
    file: String,
    issues: Vec<Issue>,
}

impl Problem {
    fn new(file: &Path, issues: Vec<Issue>) -> Self {
        Self { file: file.display().to_string(), issues }
    }
}

/// Command suggested by an extension; display-only, not yet runnable.
#[tauri::command]
pub fn extension_commands(store: State<'_, Arc<ExtensionStore>>) -> Vec<sfe_core::settings::UserCommand> {
    store.commands()
}

#[tauri::command]
pub fn extension_problems(store: State<'_, Arc<ExtensionStore>>) -> Vec<Problem> {
    store.problems().iter().map(|(dir, issues)| Problem::new(dir, issues.clone())).collect()
}

#[derive(Serialize)]
pub struct ThemeList {
    selected: String,
    themes: Vec<Theme>,
    problems: Vec<Problem>,
}

#[tauri::command(async)]
pub fn themes() -> ThemeList {
    let dir = data_dir();
    let set = load_themes(&dir.join("themes"));
    ThemeList {
        selected: load_settings(&dir).theme,
        themes: set.themes,
        problems: set.problems.into_iter().map(|(file, issues)| Problem::new(&file, issues)).collect(),
    }
}

#[tauri::command(async)]
pub fn set_theme(id: String) -> Result<(), SfeError> {
    change_settings(|settings| settings.theme = id)
}

/// Adds a folder for AI read access. Accepts only full paths to existing folders.
fn add_root(roots: &mut Vec<PathBuf>, path: &str) -> Result<(), SfeError> {
    let typed = PathBuf::from(path.trim().replace('/', "\\"));
    if !typed.is_absolute() || !typed.is_dir() {
        return Err(SfeError::new(ErrorCode::NotFound, "Không tìm thấy thư mục này. Cần đường dẫn đầy đủ."));
    }
    if !roots.iter().any(|r| same_place(r, &typed)) {
        roots.push(typed);
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiView {
    enabled: bool,
    roots: Vec<String>,
    mcp_command: String,
    /// Backed-up copy of a corrupted `settings.json`.
    broken: Option<String>,
}

fn ai_view(ai: AiSettings) -> AiView {
    let exe = std::env::current_exe().unwrap_or_default();
    AiView {
        enabled: ai.enabled,
        roots: ai.roots.iter().map(|r| r.to_string_lossy().into_owned()).collect(),
        mcp_command: exe.with_file_name("sfe.exe").to_string_lossy().into_owned(),
        broken: broken_copy(&data_dir()).map(|p| p.display().to_string()),
    }
}

/// Reads, modifies, and writes the AI section of settings.
fn change_ai(change: impl FnOnce(&mut AiSettings) -> Result<(), SfeError>) -> Result<AiView, SfeError> {
    update_settings(&data_dir(), |settings| change(&mut settings.ai)).map(|settings| ai_view(settings.ai))
}

#[tauri::command]
pub fn ai_settings() -> AiView {
    ai_view(load_settings(&data_dir()).ai)
}

#[tauri::command]
pub fn set_ai_enabled(enabled: bool) -> Result<AiView, SfeError> {
    change_ai(|ai| {
        ai.enabled = enabled;
        Ok(())
    })
}

#[tauri::command]
pub fn add_ai_root(path: String) -> Result<AiView, SfeError> {
    change_ai(|ai| add_root(&mut ai.roots, &path))
}

#[tauri::command]
pub fn remove_ai_root(path: String) -> Result<AiView, SfeError> {
    change_ai(|ai| {
        ai.roots.retain(|r| r.to_string_lossy() != path);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_root_accepts_real_folders_once() {
        let d = tempfile::tempdir().unwrap();
        let typed = d.path().to_str().unwrap().replace('\\', "/");
        let mut roots = Vec::new();
        add_root(&mut roots, &typed).unwrap();
        add_root(&mut roots, &d.path().to_str().unwrap().to_uppercase()).unwrap();
        assert_eq!(roots.len(), 1);
        assert!(!roots[0].to_str().unwrap().contains('/'));
        std::fs::write(d.path().join("a.txt"), "").unwrap();
        for bad in ["relative\\dir", "C:\\không-có-thư-mục-này", d.path().join("a.txt").to_str().unwrap(), ""] {
            assert!(add_root(&mut roots, bad).is_err(), "{bad}");
        }
        assert_eq!(roots.len(), 1);
    }
}
