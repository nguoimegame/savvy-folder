//! Reads the uninstall command an installer left in the registry.

use std::path::{Path, PathBuf};

/// Splits `command` into program and arguments, the latter kept exactly as written. Many
/// installers leave paths with spaces unquoted, so `is_file` decides where the program ends.
pub fn split_command(command: &str, is_file: impl Fn(&Path) -> bool) -> Option<(PathBuf, String)> {
    let command = command.trim();
    let split = |at: usize| (PathBuf::from(&command[..at]), command[at..].trim_start().to_string());
    if let Some(rest) = command.strip_prefix('"') {
        let (program, args) = rest.split_once('"')?;
        return (!program.trim().is_empty()).then(|| (PathBuf::from(program.trim()), args.trim_start().to_string()));
    }
    let ends = || command.match_indices(' ').map(|(at, _)| at).chain([command.len()]);
    // Requiring `.exe` keeps `C:\Program` from being run in place of `C:\Program Files\…`.
    let whole = ends().find(|&at| command[..at].to_ascii_lowercase().ends_with(".exe") && is_file(Path::new(&command[..at])));
    // Programs without a path, such as `rundll32.exe`.
    let bare = || ends().next().filter(|&at| at > 0 && !command[..at].contains(['\\', '/']));
    whole.or_else(bare).map(split)
}

/// `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`: the key name of a Windows Installer product.
pub fn is_product_code(key: &str) -> bool {
    let Some(inside) = key.strip_prefix('{').and_then(|key| key.strip_suffix('}')) else { return false };
    let parts: Vec<&str> = inside.split('-').collect();
    parts.iter().map(|part| part.len()).eq([8, 4, 4, 4, 12]) && parts.iter().all(|part| part.bytes().all(|b| b.is_ascii_hexdigit()))
}
