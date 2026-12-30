//! Address bar and shortcut commands: resolve typed text to a path and list subfolders.

use std::path::{Path, PathBuf};

use serde::Serialize;
use sfe_core::error::SfeError;
use sfe_shell::paths::{link_target, shell_folder};
use tauri::State;

use crate::sessions::Sessions;

/// Number of autocomplete suggestions while typing, and items in the `›` chevron menu.
const SUGGESTED: usize = 10;
const LISTED: usize = 500;

#[derive(Serialize)]
pub struct Named {
    name: String,
    path: String,
}

/// Expands `%VAR%` to its value. Unknown variables are left as is, matching File Explorer.
fn expand(text: &str, var: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        match after.split_once('%').and_then(|(name, tail)| Some((var(name)?, tail))) {
            Some((value, tail)) => {
                out.push_str(&value);
                rest = tail;
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

fn env(text: &str) -> String {
    expand(text, |name| (!name.is_empty()).then(|| std::env::var(name).ok()).flatten())
}

/// Partial input: parent folder to list and typed name prefix. `None` if there is no parent
/// folder yet.
fn split(text: &str) -> Option<(String, String)> {
    let text = text.replace('/', "\\");
    let at = text.rfind('\\')?;
    let (parent, prefix) = text.split_at(at + 1);
    Path::new(parent).is_absolute().then(|| (parent.to_owned(), prefix.to_owned()))
}

fn named(sessions: &Sessions, parent: &Path, prefix: &str, show_hidden: bool, limit: usize) -> Vec<Named> {
    sfe_core::places::subfolders(parent, prefix, show_hidden, limit)
        .into_iter()
        .map(|name| Named { path: sessions.remember(parent.join(&name)), name })
        .collect()
}

#[tauri::command(async)]
pub fn resolve_address(sessions: State<'_, Sessions>, text: String) -> Result<String, SfeError> {
    let text = text.trim();
    let path = match text.get(..6) {
        Some(head) if head.eq_ignore_ascii_case("shell:") => shell_folder(text)?,
        _ => return Ok(env(text)),
    };
    Ok(sessions.remember(path))
}

#[tauri::command(async)]
pub fn suggest(sessions: State<'_, Sessions>, text: String, show_hidden: bool) -> Vec<Named> {
    let Some((parent, prefix)) = split(&env(&text)) else { return Vec::new() };
    named(&sessions, &sessions.resolve(&parent), &prefix, show_hidden, SUGGESTED)
}

#[tauri::command(async)]
pub fn subfolders(sessions: State<'_, Sessions>, path: String, show_hidden: bool) -> Vec<Named> {
    named(&sessions, &sessions.resolve(&path), "", show_hidden, LISTED)
}

/// Folder targeted by the shortcut on this row; if `None`, open it as a file.
#[tauri::command(async)]
pub fn link_folder(sessions: State<'_, Sessions>, session: u32, id: u32) -> Result<Option<String>, SfeError> {
    let path: PathBuf = sessions.shell_path(session, id)?;
    let is_link = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
    let target = is_link.then(|| link_target(&path)).flatten().filter(|t| t.is_dir());
    Ok(target.map(|t| sessions.remember(t)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_variables_are_replaced_and_the_rest_kept() {
        let var = |name: &str| (name == "A").then(|| "C:\\a".to_owned());
        assert_eq!(expand("%A%\\x", var), "C:\\a\\x");
        assert_eq!(expand("%B%\\%A%", var), "%B%\\C:\\a");
        assert_eq!(expand("100% xong %", var), "100% xong %");
        assert_eq!(env("%%"), "%%");
    }

    #[test]
    fn typed_text_splits_into_folder_and_name() {
        assert_eq!(split("C:/Users/Ad"), Some(("C:\\Users\\".into(), "Ad".into())));
        assert_eq!(split("C:\\"), Some(("C:\\".into(), String::new())));
        assert_eq!(split("C:"), None);
        assert_eq!(split("x\\y"), None);
    }
}
