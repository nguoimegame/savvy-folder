//! Programs that start with Windows. Turning one off writes the same `StartupApproved` value as
//! Task Manager, so the entry itself stays and either program can turn it back on.

use std::path::Path;

use serde::Serialize;
use sfe_core::clock::now_ms;
use sfe_core::error::{ErrorCode, SfeError};
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

use crate::paths::shell_folder;
use crate::registry::Key;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

#[derive(Clone, Copy)]
enum From {
    Key(&'static str),
    Folder(&'static str),
}

struct Source {
    id: &'static str,
    root: HKEY,
    from: From,
    approved: &'static str,
}

const SOURCES: [Source; 5] = [
    Source { id: "user", root: HKEY_CURRENT_USER, from: From::Key(RUN), approved: "Run" },
    Source { id: "userFolder", root: HKEY_CURRENT_USER, from: From::Folder("shell:startup"), approved: "StartupFolder" },
    Source { id: "machine", root: HKEY_LOCAL_MACHINE, from: From::Key(RUN), approved: "Run" },
    Source { id: "machine32", root: HKEY_LOCAL_MACHINE, from: From::Key(RUN32), approved: "Run32" },
    Source { id: "machineFolder", root: HKEY_LOCAL_MACHINE, from: From::Folder("shell:common startup"), approved: "StartupFolder" },
];

#[derive(Debug, Clone, Serialize)]
pub struct StartupApp {
    /// `<source>\<name>`.
    pub id: String,
    pub name: String,
    /// Command line, or the file in the Startup folder.
    pub command: String,
    pub enabled: bool,
    /// Applies to every user: changing it needs administrator rights.
    pub locked: bool,
}

impl Source {
    fn approved(&self) -> String {
        format!(r"{APPROVED}\{}", self.approved)
    }

    /// Name and command of each entry.
    fn entries(&self) -> Vec<(String, String)> {
        match self.from {
            From::Key(path) => {
                let Some(key) = Key::open(self.root, path) else { return Vec::new() };
                key.values().into_iter().filter(|name| !name.is_empty()).filter_map(|name| Some((name.clone(), key.text(&name)?))).collect()
            }
            From::Folder(place) => {
                let Some(files) = shell_folder(place).ok().and_then(|dir| std::fs::read_dir(dir).ok()) else { return Vec::new() };
                files
                    .flatten()
                    .filter_map(|file| Some((file.file_name().into_string().ok()?, file.path().to_string_lossy().into_owned())))
                    .filter(|(name, _)| !name.eq_ignore_ascii_case("desktop.ini"))
                    .collect()
            }
        }
    }
}

/// Odd first byte means turned off. Entries without a value were never touched and are on.
fn is_on(value: Option<Vec<u8>>) -> bool {
    value.and_then(|bytes| bytes.first().copied()).is_none_or(|first| first % 2 == 0)
}

/// 12 bytes: state, then the time it was turned off as `FILETIME`.
fn state(on: bool, now_ms: i64) -> [u8; 12] {
    let mut value = [0; 12];
    value[0] = if on { 2 } else { 3 };
    if !on {
        let ticks = (now_ms + 11_644_473_600_000) * 10_000;
        value[4..].copy_from_slice(&ticks.to_le_bytes());
    }
    value
}

pub fn startup_apps() -> Vec<StartupApp> {
    SOURCES
        .iter()
        .flat_map(|source| {
            let approved = Key::open(source.root, &source.approved());
            source.entries().into_iter().map(move |(name, command)| StartupApp {
                id: format!("{}\\{name}", source.id),
                enabled: is_on(approved.as_ref().and_then(|key| key.bytes(&name))),
                name: match source.from {
                    From::Folder(_) => Path::new(&name).file_stem().unwrap_or_default().to_string_lossy().into_owned(),
                    From::Key(_) => name,
                },
                command,
                locked: source.root == HKEY_LOCAL_MACHINE,
            })
        })
        .collect()
}

pub fn set_startup_app(id: &str, on: bool) -> Result<(), SfeError> {
    let gone = || SfeError::new(ErrorCode::NotFound, "Mục khởi động này không còn nữa.");
    let (source, name) = id.split_once('\\').ok_or_else(gone)?;
    let source = SOURCES.iter().find(|s| s.id == source).ok_or_else(gone)?;
    if source.root == HKEY_LOCAL_MACHINE {
        return Err(SfeError::new(ErrorCode::Unsupported, "Mục này áp dụng cho mọi người dùng, hãy đổi trong Task Manager."));
    }
    if !source.entries().iter().any(|(entry, _)| entry == name) {
        return Err(gone());
    }
    Key::create(source.root, &source.approved())
        .and_then(|key| key.set_bytes(name, &state(on, now_ms())))
        .map_err(|e| SfeError::new(ErrorCode::Io, format!("Không đổi được mục khởi động: {}", e.message())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::RegDeleteTreeW;
    use windows::core::w;

    #[test]
    fn states_match_what_task_manager_writes() {
        assert!(is_on(None) && is_on(Some(vec![])) && is_on(Some(vec![2, 0])) && is_on(Some(vec![6])));
        assert!(!is_on(Some(vec![3, 0])) && !is_on(Some(vec![7])));
        assert_eq!(state(true, 5), [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        // 1970-01-01 as FILETIME.
        assert_eq!(state(false, 0)[4..], 116_444_736_000_000_000i64.to_le_bytes());
        assert!(!is_on(Some(state(false, 0).to_vec())));
    }

    #[test]
    fn values_survive_a_round_trip() {
        let path = format!(r"Software\SavvyFolderTest\{}", std::process::id());
        let written = Key::create(HKEY_CURRENT_USER, &path).unwrap();
        written.set_bytes("tên có dấu", &state(false, 1)).unwrap();
        let key = Key::open(HKEY_CURRENT_USER, &path).unwrap();
        assert_eq!(key.values(), ["tên có dấu"]);
        assert_eq!(key.bytes("tên có dấu").unwrap(), state(false, 1));
        assert_eq!(key.bytes("vắng"), None);
        drop((written, key));
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, w!("Software\\SavvyFolderTest")) };
    }

    #[test]
    fn unknown_or_shared_entries_are_refused() {
        assert_eq!(set_startup_app(r"user\không có mục này", false).unwrap_err().code, ErrorCode::NotFound);
        assert_eq!(set_startup_app("x", false).unwrap_err().code, ErrorCode::NotFound);
        assert_eq!(set_startup_app(r"machine\bất kỳ", false).unwrap_err().code, ErrorCode::Unsupported);
        // Listing must never fail, whatever is installed.
        let _ = startup_apps();
    }
}
