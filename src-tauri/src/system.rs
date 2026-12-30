//! Browse non-filesystem locations (network, FTP) and set the app as the default file explorer.

use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::process::background;
use sfe_core::sftp::{Client, is_sftp};
use sfe_core::sync::lock;
use sfe_shell::{BrowseRequest, ShellEntry, browse, browse_detached};
use tauri::State;

use crate::sessions::Sessions;
use crate::support::{Working, app_exe, blocking, host_exe};

const CREATE_NEW_CONSOLE: u32 = 0x10;

/// Ways to open a terminal window, in priority order. The folder is passed as the working
/// directory rather than on the command line: `wt` treats `;` as a command separator, so a folder
/// name could be executed as a command.
fn terminals(dir: &Path) -> [Command; 2] {
    let mut wt = Command::new("wt.exe");
    wt.args(["-d", "."]);
    let mut shell = Command::new("powershell.exe");
    shell.creation_flags(CREATE_NEW_CONSOLE);
    [wt, shell].map(|mut command| {
        command.current_dir(dir);
        command
    })
}

#[tauri::command(async)]
pub fn open_terminal(sessions: State<'_, Sessions>, session: u32) -> Result<(), SfeError> {
    let dir = sessions.shell_dir(session)?;
    let mut failed = None;
    for mut command in terminals(&dir) {
        match command.spawn() {
            Ok(_) => return Ok(()),
            Err(e) => failed = Some(e),
        }
    }
    Err(SfeError::from_io(&failed.expect("có ít nhất một cách mở")))
}

/// Only listed items can be opened or copied, so the webview cannot run arbitrary paths.
#[derive(Default)]
pub struct Browsed(Mutex<HashSet<String>>);

impl Browsed {
    fn allow(&self, parsing: &[String]) -> Result<(), SfeError> {
        let seen = lock(&self.0);
        if parsing.iter().all(|p| seen.contains(p)) {
            return Ok(());
        }
        Err(SfeError::new(ErrorCode::NotFound, "Mục này không còn trong danh sách."))
    }
}

/// `place`: `network`, or a Shell-readable name (`\\server`, `ftp://…`, `::{…}`).
#[tauri::command]
pub async fn shell_list(browsed: State<'_, Browsed>, place: String) -> Result<Vec<ShellEntry>, SfeError> {
    let shown = place.clone();
    if is_sftp(&place) {
        let found: Vec<ShellEntry> = blocking(move || Client::default().list(&place))
            .await?
            .into_iter()
            .map(|e| ShellEntry { name: e.name, parsing: e.url, folder: e.folder })
            .collect();
        let mut seen = lock(&browsed.0);
        seen.extend(found.iter().map(|e| e.parsing.clone()));
        seen.insert(shown);
        drop(seen);
        return Ok(found);
    }
    let exe = host_exe()?;
    let request = match place.as_str() {
        "network" => BrowseRequest::Network,
        _ => BrowseRequest::Folder(place),
    };
    let found = blocking(move || browse(&exe, &request, Duration::from_secs(30))).await?;
    let mut seen = lock(&browsed.0);
    seen.extend(found.iter().map(|e| e.parsing.clone()));
    // If it can be read, it can also be pasted into.
    seen.insert(shown);
    drop(seen);
    Ok(found)
}

/// Connected phones and cameras, for the sidebar.
#[tauri::command]
pub async fn devices(browsed: State<'_, Browsed>) -> Result<Vec<ShellEntry>, SfeError> {
    let exe = host_exe()?;
    let found = blocking(move || browse(&exe, &BrowseRequest::Devices, Duration::from_secs(10))).await?;
    lock(&browsed.0).extend(found.iter().map(|e| e.parsing.clone()));
    Ok(found)
}

#[tauri::command(async)]
pub fn shell_open(browsed: State<'_, Browsed>, parsing: String) -> Result<(), SfeError> {
    browsed.allow(std::slice::from_ref(&parsing))?;
    browse_detached(&host_exe()?, &BrowseRequest::Open(parsing))
}

/// Copy files from the clipboard into a location opened from the Network page. Original files are
/// always kept, even if they were Cut.
#[tauri::command]
pub async fn shell_paste(browsed: State<'_, Browsed>, place: String) -> Result<String, SfeError> {
    browsed.allow(std::slice::from_ref(&place))?;
    let Some((paths, _)) = sfe_core::clipboard::read().filter(|(paths, _)| !paths.is_empty()) else {
        return Ok("Không có file nào để dán. Hãy sao chép file trước.".into());
    };
    if is_sftp(&place) {
        let sent = blocking(move || {
            let _working = Working::start();
            Client::default().upload(&place, &paths)
        })
        .await?;
        return Ok(format!("Đã gửi {sent} mục lên máy chủ"));
    }
    if place.to_ascii_lowercase().starts_with("ftp://") {
        let sent = blocking(move || {
            let _working = Working::start();
            sfe_core::upload::ftp(&place, &paths, || false)
        })
        .await?;
        return Ok(format!("Đã gửi {sent} file lên máy chủ"));
    }
    let items = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    browse_detached(&host_exe()?, &BrowseRequest::Copy { items, dest: place, silent: false })?;
    Ok("Windows đang chép".into())
}

/// Copy to the Downloads folder; Windows shows its own progress.
#[tauri::command]
pub async fn shell_copy_to_downloads(browsed: State<'_, Browsed>, items: Vec<String>) -> Result<String, SfeError> {
    browsed.allow(&items)?;
    let profile = std::env::var_os("USERPROFILE").ok_or_else(|| SfeError::new(ErrorCode::NotFound, "Không tìm thấy thư mục người dùng."))?;
    let dest = PathBuf::from(profile).join("Downloads").to_string_lossy().into_owned();
    if items.iter().any(|i| is_sftp(i)) {
        let into = PathBuf::from(&dest);
        blocking(move || {
            let _working = Working::start();
            Client::default().download(&items, &into)
        })
        .await?;
        return Ok(dest);
    }
    browse_detached(&host_exe()?, &BrowseRequest::Copy { items, dest: dest.clone(), silent: false })?;
    Ok(dest)
}

#[tauri::command]
pub fn drive_mask() -> u32 {
    sfe_core::drive_mask()
}

#[tauri::command(async)]
pub fn map_drive(connect: bool) -> Result<(), SfeError> {
    let request = if connect { BrowseRequest::MapDrive } else { BrowseRequest::UnmapDrive };
    browse_detached(&host_exe()?, &request)
}

/// Key that Win E uses to open a new File Explorer window.
const WIN_E: &str = r"CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}";
const CLASSES: &str = r"HKCU\Software\Classes";

/// Whether the default value of `key` equals `value`. Do not use `reg query /ve /f`: with `/ve`,
/// it ignores `/f` and always reports a match.
fn holds(key: &str, value: &str) -> bool {
    let key = key.strip_prefix(r"HKCU\").unwrap_or(key);
    sfe_shell::paths::user_default_value(key).is_some_and(|found| found.to_string_lossy().eq_ignore_ascii_case(value))
}

fn reg(args: &[&str]) -> Result<bool, SfeError> {
    let out = background("reg.exe").args(args).output().map_err(|e| SfeError::from_io(&e))?;
    Ok(out.status.success())
}

/// Whether the app at `exe` owns folders, drives, and Win E. If another app reclaims any of the
/// three, or the app has moved, it is no longer the default.
fn is_default(base: &str, exe: &Path) -> bool {
    let exe = exe.display();
    let open = format!("\"{exe}\" --open \"%1\"");
    [
        (format!(r"{base}\Directory\shell"), "sfe".to_string()),
        (format!(r"{base}\Directory\shell\sfe\command"), open.clone()),
        (format!(r"{base}\Drive\shell"), "sfe".to_string()),
        (format!(r"{base}\Drive\shell\sfe\command"), open),
        (format!(r"{base}\{WIN_E}\shell\opennewwindow\command"), format!("\"{exe}\"")),
    ]
    .iter()
    .all(|(key, value)| holds(key, value))
}

/// Register or unregister this app for opening folders, drives, and Win E, for the current user
/// only.
fn write_default(base: &str, exe: &Path, on: bool) -> Result<(), SfeError> {
    let exe = exe.display();
    let keys = [
        (format!(r"{base}\Directory\shell"), Some(format!("\"{exe}\" --open \"%1\""))),
        (format!(r"{base}\Drive\shell"), Some(format!("\"{exe}\" --open \"%1\""))),
        (format!(r"{base}\{WIN_E}\shell"), Some(format!("\"{exe}\""))),
    ];
    for (shell, command) in keys {
        let verb = if shell.contains("CLSID") { "opennewwindow" } else { "sfe" };
        let key = format!(r"{shell}\{verb}\command");
        if on {
            let command = command.unwrap_or_default();
            let mut done = reg(&["add", &key, "/ve", "/d", &command, "/f"])?;
            if verb == "sfe" {
                done &= reg(&["add", &shell, "/ve", "/d", verb, "/f"])?;
            } else {
                // Empty value prevents Windows from using Explorer's COM handler.
                done &= reg(&["add", &key, "/v", "DelegateExecute", "/d", "", "/f"])?;
            }
            if !done {
                return Err(SfeError::new(ErrorCode::Io, "Không ghi được vào registry."));
            }
        } else {
            reg(&["delete", &format!(r"{shell}\{verb}"), "/f"])?;
            // Only remove the default value if this app set it.
            if verb == "sfe" && holds(&shell, "sfe") {
                reg(&["delete", &shell, "/ve", "/f"])?;
            }
        }
    }
    Ok(())
}

#[tauri::command(async)]
pub fn is_default_explorer() -> Result<bool, SfeError> {
    let exe = app_exe()?;
    Ok(is_default(CLASSES, &exe))
}

#[tauri::command(async)]
pub fn set_default_explorer(on: bool) -> Result<(), SfeError> {
    let exe = app_exe()?;
    write_default(CLASSES, &exe, on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_gets_the_folder_without_putting_it_on_the_command_line() {
        let dir = Path::new(r"C:\a; calc & x");
        for command in terminals(dir) {
            assert_eq!(command.get_current_dir(), Some(dir));
            assert!(command.get_args().all(|a| a == "-d" || a == "."));
        }
    }

    #[test]
    fn default_explorer_keys_are_added_and_removed() {
        // Scratch key, does not touch real settings.
        let root = format!(r"HKCU\Software\sfe-test-{}", std::process::id());
        let command = format!(r"{root}\Directory\shell\sfe\command");
        write_default(&root, Path::new(r"C:\a b\app.exe"), true).unwrap();
        assert!(holds(&command, r#""C:\a b\app.exe" --open "%1""#));
        assert!(reg(&["query", &format!(r"{root}\{WIN_E}\shell\opennewwindow\command"), "/v", "DelegateExecute"]).unwrap());
        write_default(&root, Path::new(r"C:\a b\app.exe"), false).unwrap();
        assert!(!reg(&["query", &command]).unwrap());
        reg(&["delete", &root, "/f"]).unwrap();
    }

    #[test]
    fn default_means_every_key_points_to_this_app() {
        let root = format!(r"HKCU\Software\sfe-test-is-{}", std::process::id());
        let app = Path::new(r"C:\Thư mục (1)\app.exe");
        assert!(!is_default(&root, app));
        write_default(&root, app, true).unwrap();
        assert!(is_default(&root, app));
        // App has moved.
        assert!(!is_default(&root, Path::new(r"D:\app.exe")));
        // Another app reclaimed drives.
        reg(&["add", &format!(r"{root}\Drive\shell"), "/ve", "/d", "other", "/f"]).unwrap();
        assert!(!is_default(&root, app));
        write_default(&root, app, false).unwrap();
        assert!(!is_default(&root, app));
        // Unregistering this app must not erase another app's choice.
        assert!(holds(&format!(r"{root}\Drive\shell"), "other"));
        assert!(!holds(&format!(r"{root}\Directory\shell"), "sfe"));
        reg(&["delete", &root, "/f"]).unwrap();
    }

    #[test]
    fn only_listed_items_can_be_opened() {
        let browsed = Browsed::default();
        assert!(browsed.allow(&["C:\\x".into()]).is_err());
        browsed.0.lock().unwrap().insert("C:\\x".into());
        assert!(browsed.allow(&["C:\\x".into()]).is_ok());
    }
}
