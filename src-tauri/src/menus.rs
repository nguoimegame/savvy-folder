//! Windows menus and commands for selected items. All run in a helper process.

use std::path::PathBuf;
use std::sync::Arc;

use sfe_core::error::{ErrorCode, SfeError};
use sfe_shell::{LoadedMenu, MenuOutcome, ShellHost, WinVerb};
use tauri::State;

use crate::sessions::Sessions;
use crate::support::on_shell;
use crate::zips::unzip_to_temp;

/// Runs off the main thread because the menu blocks waiting for the user.
#[tauri::command]
pub async fn show_context_menu(
    sessions: State<'_, Sessions>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    ids: Vec<u32>,
) -> Result<MenuOutcome, SfeError> {
    let paths = sessions.menu_paths(session, &ids)?;
    let source = sessions.get(session)?;
    on_shell(shell, move |shell| {
        let outcome = shell.show(&paths, None)?;
        if outcome == MenuOutcome::Invoked {
            source.refresh(&ids);
        }
        Ok(outcome)
    })
    .await
}

#[tauri::command]
pub async fn show_folder_menu(sessions: State<'_, Sessions>, shell: State<'_, Arc<ShellHost>>, session: u32) -> Result<MenuOutcome, SfeError> {
    let dir = sessions.folder(session)?.dir().to_path_buf();
    on_shell(shell, move |shell| shell.background_menu(&dir)).await
}

/// Third-party app commands for the custom-drawn menu.
#[tauri::command]
pub async fn menu_load(
    sessions: State<'_, Sessions>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    ids: Vec<u32>,
) -> Result<LoadedMenu, SfeError> {
    let paths = sessions.menu_paths(session, &ids)?;
    on_shell(shell, move |shell| shell.load(&paths)).await
}

/// Runs a command from the loaded menu. Target files come from load time; `ids` only tells
/// which items to refresh.
#[tauri::command]
pub async fn menu_run(
    sessions: State<'_, Sessions>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    ids: Vec<u32>,
    token: u32,
    item: u32,
) -> Result<MenuOutcome, SfeError> {
    let source = sessions.get(session)?;
    on_shell(shell, move |shell| {
        let outcome = shell.invoke(token, item)?;
        if outcome == MenuOutcome::Invoked {
            source.refresh(&ids);
        }
        Ok(outcome)
    })
    .await
}

#[tauri::command]
pub async fn menu_release(shell: State<'_, Arc<ShellHost>>, token: u32) -> Result<(), SfeError> {
    on_shell(shell, move |shell| shell.release(token)).await
}

#[tauri::command]
pub async fn share_items(sessions: State<'_, Sessions>, shell: State<'_, Arc<ShellHost>>, session: u32, ids: Vec<u32>) -> Result<(), SfeError> {
    let paths = sessions.menu_paths(session, &ids)?;
    on_shell(shell, move |shell| shell.verb(WinVerb::Share, &paths)).await
}

#[tauri::command]
pub async fn open_with(sessions: State<'_, Sessions>, shell: State<'_, Arc<ShellHost>>, session: u32, id: u32) -> Result<(), SfeError> {
    let path = sessions.shell_path(session, id)?;
    on_shell(shell, move |shell| shell.open_with(&path)).await
}

fn send_to_dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\SendTo"))
}

/// Names of targets in the user's SendTo folder.
#[tauri::command(async)]
pub fn send_targets() -> Vec<String> {
    let Some(entries) = send_to_dir().and_then(|d| std::fs::read_dir(d).ok()) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| !n.eq_ignore_ascii_case("desktop.ini"))
        .collect();
    names.sort();
    names
}

#[tauri::command]
pub async fn send_to(sessions: State<'_, Sessions>, shell: State<'_, Arc<ShellHost>>, session: u32, ids: Vec<u32>, target: String) -> Result<(), SfeError> {
    let paths = sessions.menu_paths(session, &ids)?;
    // Accept only listed names, never arbitrary paths.
    let dir = send_to_dir().filter(|_| send_targets().contains(&target));
    let target = dir.ok_or_else(|| SfeError::new(ErrorCode::NotFound, "Đích này không còn nữa."))?.join(target);
    on_shell(shell, move |shell| shell.send_to(&target, &paths)).await
}

#[tauri::command]
pub async fn file_properties(
    sessions: State<'_, Sessions>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    ids: Vec<u32>,
) -> Result<(), SfeError> {
    let paths = sessions.menu_paths(session, &ids)?;
    on_shell(shell, move |shell| shell.properties(&paths)).await
}

/// Double-clicks a file.
#[tauri::command]
pub async fn open_item(
    sessions: State<'_, Sessions>,
    shell: State<'_, Arc<ShellHost>>,
    session: u32,
    id: u32,
) -> Result<(), SfeError> {
    let inside = sessions.folder(session).ok().and_then(|listing| {
        let (archive, inner) = listing.archive()?.clone();
        Some((archive, inner, listing.names_of(&[id]).pop()?))
    });
    if let Some((archive, inner, name)) = inside {
        // Opening a file inside a ZIP: extract to a temp folder first and open that copy.
        return on_shell(shell, move |shell| {
            let made = unzip_to_temp(&archive, &inner, &[name])?;
            made.first().map_or(Ok(()), |path| shell.open(path))
        })
        .await;
    }
    let path = sessions.shell_path(session, id)?;
    on_shell(shell, move |shell| shell.open(&path)).await
}

/// Ejects a removable drive or opens the Windows Format dialog.
#[tauri::command]
pub async fn drive_command(shell: State<'_, Arc<ShellHost>>, path: String, verb: WinVerb) -> Result<(), SfeError> {
    let root = crate::places::drive_root(&path)?;
    on_shell(shell, move |shell| shell.verb(verb, &[root])).await
}
