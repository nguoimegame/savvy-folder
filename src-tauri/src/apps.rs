//! Installed apps, largest first, and starting their own uninstallers.

use std::path::{Component, Path};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use sfe_core::error::SfeError;
use sfe_core::foldersize::folder_size;
use sfe_core::sync::lock;
use sfe_shell::InstalledApp;

use crate::support::blocking;

/// Measuring folders stops after this long; the remaining sizes stay unknown.
const MEASURED: Duration = Duration::from_secs(2);
/// Folders measured at the same time, so one large folder does not use up the time of the others.
const LANES: usize = 4;

#[derive(Serialize)]
pub struct AppRow {
    id: String,
    name: String,
    publisher: String,
    version: String,
    size: Option<u64>,
}

/// Some installers register a drive root or a shared folder as their own.
fn is_own_folder(folder: &Path) -> bool {
    let shared = ["Program Files", "Program Files (x86)", "ProgramData", "Common Files", "Windows", "System32", "Programs", "Users"];
    let names: Vec<_> = folder.components().filter(|c| matches!(c, Component::Normal(_))).collect();
    let windows = std::env::var_os("SystemRoot").is_some_and(|root| sfe_core::path::key(folder).starts_with(&sfe_core::path::key(Path::new(&root))));
    folder.is_absolute() && !windows && names.last().is_some_and(|last| !shared.iter().any(|name| last.as_os_str().eq_ignore_ascii_case(name)))
}

/// Fills in sizes the installers did not declare.
fn measure(apps: &mut [InstalledApp]) {
    let end = Instant::now() + MEASURED;
    let unknown = apps.iter_mut().filter(|app| app.size.is_none() && app.folder.as_deref().is_some_and(is_own_folder));
    let waiting = Mutex::new(unknown);
    std::thread::scope(|scope| {
        for _ in 0..LANES {
            scope.spawn(|| {
                loop {
                    let Some(app) = lock(&waiting).next() else { return };
                    let folder = app.folder.as_deref().unwrap_or(Path::new(""));
                    app.size = folder_size(folder, || Instant::now() > end).filter(|&size| size > 0);
                }
            });
        }
    });
}

#[tauri::command]
pub async fn installed_apps() -> Result<Vec<AppRow>, SfeError> {
    blocking(|| {
        let mut apps = sfe_shell::installed_apps();
        measure(&mut apps);
        let mut apps: Vec<AppRow> =
            apps.into_iter().map(|app| AppRow { id: app.id, name: app.name, publisher: app.publisher, version: app.version, size: app.size }).collect();
        apps.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        Ok(apps)
    })
    .await
}

/// Opens the uninstaller of the app itself; the user decides there.
#[tauri::command]
pub async fn uninstall_app(id: String) -> Result<(), SfeError> {
    blocking(move || sfe_shell::uninstall_app(&id)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_folders_are_not_measured_as_one_app() {
        assert!(is_own_folder(Path::new(r"C:\Program Files\Steam")));
        for folder in [r"C:\", "", r"C:\Program Files", r"c:\program files (x86)\", r"C:\Windows\Installer", "Steam"] {
            assert!(!is_own_folder(Path::new(folder)), "{folder}");
        }
    }
}
