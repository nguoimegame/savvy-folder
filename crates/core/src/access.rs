//! Caller read access. For AI, every path must stay inside user-selected folders.

use std::path::{Component, Path, PathBuf, Prefix};

use crate::error::{ErrorCode, SfeError};
use crate::path::{exact, plain};
use crate::settings::AiSettings;

/// Who is calling. The user can read anywhere Windows allows; AI is limited to selected folders.
pub enum Caller {
    User,
    Ai(AiSettings),
}

/// Lowercase components of a normal full path. `None` for relative paths, `..`, ADS streams,
/// `\\.\` device paths, and `\\?\` paths.
fn parts(path: &Path) -> Option<Vec<String>> {
    if !path.is_absolute() {
        return None;
    }
    path.components()
        .map(|component| match component {
            Component::Prefix(prefix) => match prefix.kind() {
                Prefix::Disk(letter) => Some(format!("{}:", letter.to_ascii_lowercase() as char)),
                Prefix::UNC(server, share) => {
                    Some(format!(r"\\{}\{}", server.to_string_lossy(), share.to_string_lossy()).to_lowercase())
                }
                _ => None,
            },
            Component::RootDir => Some(r"\".into()),
            Component::Normal(name) => Some(name.to_string_lossy().to_lowercase()).filter(|n| !n.contains(':')),
            Component::CurDir | Component::ParentDir => None,
        })
        .collect()
}

/// Real path formatted for reading: keep `\\?\` only when omitting it would read the wrong file.
fn usable(real: &Path) -> PathBuf {
    exact(&plain(real))
}

fn outside() -> SfeError {
    SfeError::new(ErrorCode::OutsideScope, "Đường dẫn nằm ngoài các thư mục AI được phép đọc.")
}

impl Caller {
    /// Return the real path (with all junctions and links resolved) if the caller may read it.
    pub fn check(&self, path: &Path) -> Result<PathBuf, SfeError> {
        let Caller::Ai(settings) = self else {
            return exact(path).canonicalize().map(|real| usable(&real)).map_err(|e| SfeError::from_io(&e));
        };
        if !settings.enabled {
            return Err(SfeError::new(ErrorCode::Disabled, "Quyền cho AI đang tắt. Bật trong Cài đặt."));
        }
        let roots: Vec<(PathBuf, PathBuf)> = settings
            .roots
            .iter()
            .filter_map(|root| Some((plain(root), exact(root).canonicalize().ok()?)))
            .collect();

        // Compare strings before touching the disk: merely attempting to open `\\unknown-host\x` makes Windows
        // send credentials to that host.
        let asked = parts(path).ok_or_else(outside)?;
        let under = |root: &Path| parts(root).is_some_and(|root| asked.starts_with(&root));
        if !roots.iter().any(|(shown, real)| under(shown) || under(&plain(real))) {
            return Err(outside());
        }

        // Check against the real path. If the item does not exist, check the nearest existing parent folder
        // so we do not leak whether a file outside the allowed area exists.
        let allowed = |real: &Path| roots.iter().any(|(_, root)| real.starts_with(root));
        let mut failure = None;
        for (depth, candidate) in path.ancestors().enumerate() {
            match exact(candidate).canonicalize() {
                Ok(real) if !allowed(&real) => return Err(outside()),
                Ok(real) => return match failure {
                    None => Ok(usable(&real)),
                    Some(error) => Err(error),
                },
                Err(e) if depth == 0 => failure = Some(SfeError::from_io(&e)),
                Err(_) => {}
            }
        }
        Err(outside())
    }
}
