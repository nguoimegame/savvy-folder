//! Create folders, new files from templates, and shortcuts.

use std::path::Path;

use serde::Serialize;
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::fileop::{FileOp, free_name};
use sfe_shell::new_templates;
use tauri::{State, WebviewWindow};

use super::Files;
use super::engine::{OpSummary, Verb};
use crate::sessions::Sessions;
use crate::support::blocking;

#[tauri::command]
pub async fn file_new(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    folder: bool,
    name: String,
) -> Result<OpSummary, SfeError> {
    let dir = sessions.shell_dir(session)?;
    let operator = files.operator(&window);
    blocking(move || {
        let op = if folder {
            FileOp::NewFolder { name: free_name(&dir, &name, ""), dir: dir.clone() }
        } else {
            FileOp::NewFile { name: free_name(&dir, &name, ".txt"), dir: dir.clone() }
        };
        operator.execute(vec![op], Verb::Create, Some(&dir))
    })
    .await
}

#[derive(Serialize)]
pub struct NewType {
    ext: &'static str,
    label: &'static str,
}

#[tauri::command(async)]
pub fn new_types() -> Vec<NewType> {
    new_templates().into_iter().map(|t| NewType { ext: t.ext, label: t.label }).collect()
}

#[tauri::command]
pub async fn file_new_from(
    window: WebviewWindow,
    files: State<'_, Files>,
    sessions: State<'_, Sessions>,
    session: u32,
    ext: String,
    name: String,
) -> Result<OpSummary, SfeError> {
    let dir = sessions.shell_dir(session)?;
    let operator = files.operator(&window);
    blocking(move || {
        let template = new_templates()
            .into_iter()
            .find(|t| t.ext == ext)
            .ok_or_else(|| SfeError::new(ErrorCode::NotFound, "Máy không còn đăng ký loại file này."))?;
        let name = free_name(&dir, &name, &format!(".{}", template.ext));
        let op = match template.source {
            Some(from) => FileOp::Template { from, dir: dir.clone(), name },
            None => FileOp::NewFile { dir: dir.clone(), name },
        };
        operator.execute(vec![op], Verb::Create, Some(&dir))
    })
    .await
}

/// New shortcut via the Windows wizard: it asks for the target and writes into this empty file.
#[tauri::command(async)]
pub fn new_shortcut(sessions: State<'_, Sessions>, session: u32, name: String) -> Result<(), SfeError> {
    let dir = sessions.shell_dir(session)?;
    let path = dir.join(free_name(&dir, &name, ".lnk"));
    std::fs::File::create_new(&path).map_err(|e| SfeError::from_io(&e))?;
    shortcut_wizard(&path).spawn().map_err(|e| SfeError::from_io(&e))?;
    Ok(())
}

fn shortcut_wizard(path: &Path) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new("rundll32.exe");
    // Do not quote: rundll32 takes the rest of the line as the path and exits immediately if quoted.
    command.raw_arg(format!("appwiz.cpl,NewLinkHere {}", path.display()));
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "mở trình hướng dẫn thật trên màn hình: cargo test -- --ignored shortcut_wizard"]
    fn shortcut_wizard_stays_open() {
        let d = tempfile::tempdir().unwrap();
        let link = d.path().join("Lối tắt mới.lnk");
        std::fs::File::create_new(&link).unwrap();
        let mut wizard = shortcut_wizard(&link).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(3));
        let exited = wizard.try_wait().unwrap();
        let _ = wizard.kill();
        assert!(exited.is_none(), "rundll32 thoát ngay: {exited:?}");
    }
}
