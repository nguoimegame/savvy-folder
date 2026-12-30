//! Installed programs and their uninstallers, as registered with Windows. Excludes Store apps.

use std::path::{Path, PathBuf};

use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::uninstall::{is_product_code, split_command};
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HRESULT, PCWSTR, w};

use crate::paths::apartment;
use crate::registry::Key;
use crate::wide::encode_z;

const PLACES: [(&str, HKEY, &str); 3] = [
    ("machine", HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    ("machine32", HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    ("user", HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
];

#[derive(Debug, Clone)]
pub struct InstalledApp {
    /// Where the app is registered: `<place>\<key name>`. Valid until it is uninstalled.
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// Bytes, as declared by the installer.
    pub size: Option<u64>,
    pub folder: Option<PathBuf>,
}

/// How to start an uninstaller.
#[derive(Debug, PartialEq)]
struct Uninstaller {
    program: PathBuf,
    args: String,
}

fn system32() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32")
}

fn uninstaller(key: &Key, name: &str) -> Option<Uninstaller> {
    // MSI products often register `/I`, which offers repair instead of removal.
    if key.number("WindowsInstaller") == Some(1) && is_product_code(name) {
        return Some(Uninstaller { program: system32().join("msiexec.exe"), args: format!("/X{name}") });
    }
    let (program, args) = split_command(&key.text("UninstallString")?, Path::is_file)?;
    // Never let the search for a bare name reach the current folder.
    let program = if program.is_absolute() { program } else { system32().join(program) };
    Some(Uninstaller { program, args })
}

/// Reads one entry, skipping what Windows Settings also hides: components, patches, and programs
/// that cannot be removed.
fn read(place: &str, key: &Key, name: &str) -> Option<InstalledApp> {
    let hidden = key.number("SystemComponent") == Some(1)
        || key.number("NoRemove") == Some(1)
        || key.text("ParentKeyName").is_some()
        || key.text("ReleaseType").is_some_and(|kind| kind.contains("Update") || kind == "Hotfix");
    if hidden {
        return None;
    }
    let shown = key.text("DisplayName")?;
    uninstaller(key, name)?;
    Some(InstalledApp {
        id: format!("{place}\\{name}"),
        name: shown,
        publisher: key.text("Publisher").unwrap_or_default(),
        version: key.text("DisplayVersion").unwrap_or_default(),
        size: key.number("EstimatedSize").filter(|&kb| kb > 0).map(|kb| u64::from(kb) * 1024),
        folder: key.text("InstallLocation").map(|path| PathBuf::from(path.trim_matches('"'))),
    })
}

pub fn installed_apps() -> Vec<InstalledApp> {
    let mut apps: Vec<InstalledApp> = Vec::new();
    for (place, root, path) in PLACES {
        let Some(all) = Key::open(root, path) else { continue };
        for name in all.children() {
            let Some(app) = all.child(&name).and_then(|key| read(place, &key, &name)) else { continue };
            // Some installers register the same program in both the 32-bit and 64-bit lists.
            if !apps.iter().any(|a| a.name == app.name && a.version == app.version && a.publisher == app.publisher) {
                apps.push(app);
            }
        }
    }
    apps
}

/// Starts the uninstaller registered for `id` and returns without waiting for it. Does nothing if
/// the user declines elevation.
pub fn uninstall_app(id: &str) -> Result<(), SfeError> {
    let gone = || SfeError::new(ErrorCode::NotFound, "Ứng dụng này không còn được cài.");
    let (place, name) = id.split_once('\\').ok_or_else(gone)?;
    let (_, root, path) = PLACES.into_iter().find(|p| p.0 == place).ok_or_else(gone)?;
    let key = Key::open(root, path).and_then(|all| all.children().into_iter().find(|child| child == name).and_then(|child| all.child(&child))).ok_or_else(gone)?;
    let found = uninstaller(&key, name).ok_or_else(gone)?;
    if !found.program.is_file() {
        return Err(SfeError::new(ErrorCode::NotFound, "Trình gỡ của ứng dụng này không còn trên máy."));
    }
    start(&found)
}

fn start(uninstaller: &Uninstaller) -> Result<(), SfeError> {
    let file = encode_z(&uninstaller.program);
    let args = encode_z(Path::new(&uninstaller.args));
    let folder = encode_z(uninstaller.program.parent().unwrap_or(Path::new("")));
    apartment(move || {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC,
            // Lets Windows ask for administrator rights when the uninstaller needs them.
            lpVerb: w!("open"),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            lpDirectory: PCWSTR(folder.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        match unsafe { ShellExecuteExW(&mut info) } {
            Err(e) if e.code() != HRESULT::from_win32(ERROR_CANCELLED.0) => Err(SfeError::new(ErrorCode::Io, format!("Không mở được trình gỡ: {}", e.message()))),
            _ => Ok(()),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_app_has_a_name_and_an_uninstaller() {
        for app in installed_apps() {
            assert!(!app.name.is_empty() && app.id.contains('\\'), "{app:?}");
        }
    }

    #[test]
    fn unknown_apps_are_refused() {
        for id in ["", "user", r"user\khong co app nay", r"khac\Steam", r"user\..\Run"] {
            assert_eq!(uninstall_app(id).unwrap_err().code, ErrorCode::NotFound, "{id}");
        }
    }
}
