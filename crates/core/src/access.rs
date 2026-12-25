//! Quyền đọc của người gọi. Với AI, mọi đường dẫn phải nằm trong thư mục người dùng đã chọn.

use std::path::{Component, Path, PathBuf, Prefix};

use crate::error::{ErrorCode, SfeError};
use crate::settings::AiSettings;

/// Ai đang gọi. Người dùng được đọc mọi nơi Windows cho phép; AI chỉ trong các thư mục đã chọn.
pub enum Caller {
    User,
    Ai(AiSettings),
}

/// Bỏ tiền tố `\\?\` mà `canonicalize` thêm vào, để đường dẫn trả ra dùng lại được.
fn plain(path: PathBuf) -> PathBuf {
    let Some(text) = path.to_str() else { return path };
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{share}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => path,
    }
}

/// Các thành phần (chữ thường) của một đường dẫn đầy đủ kiểu thường. `None` cho đường dẫn
/// tương đối, `..`, luồng ADS, đường dẫn thiết bị `\\.\` và dạng `\\?\`.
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

fn outside() -> SfeError {
    SfeError::new(ErrorCode::OutsideScope, "Đường dẫn nằm ngoài các thư mục AI được phép đọc.")
}

impl Caller {
    /// Trả đường dẫn thật (đã đi hết junction và liên kết) nếu người gọi được đọc nó.
    pub fn check(&self, path: &Path) -> Result<PathBuf, SfeError> {
        let Caller::Ai(settings) = self else {
            return path.canonicalize().map(plain).map_err(|e| SfeError::from_io(&e));
        };
        if !settings.enabled {
            return Err(SfeError::new(ErrorCode::Disabled, "Quyền cho AI đang tắt. Bật trong Cài đặt."));
        }
        let roots: Vec<(PathBuf, PathBuf)> = settings
            .roots
            .iter()
            .filter_map(|root| Some((plain(root.clone()), root.canonicalize().ok()?)))
            .collect();

        // So chữ trước khi đụng tới ổ đĩa: chỉ cần thử mở `\\máy-lạ\x` là Windows đã gửi
        // thông tin đăng nhập sang máy đó.
        let asked = parts(path).ok_or_else(outside)?;
        let under = |root: &Path| parts(root).is_some_and(|root| asked.starts_with(&root));
        if !roots.iter().any(|(shown, real)| under(shown) || under(&plain(real.clone()))) {
            return Err(outside());
        }

        // Kiểm tra trên đường dẫn thật. Mục không tồn tại thì xét thư mục cha gần nhất còn có,
        // để không lộ việc file ngoài vùng cho phép có tồn tại hay không.
        let allowed = |real: &Path| roots.iter().any(|(_, root)| real.starts_with(root));
        let mut failure = None;
        for (depth, candidate) in path.ancestors().enumerate() {
            match candidate.canonicalize() {
                Ok(real) if !allowed(&real) => return Err(outside()),
                Ok(real) => return match failure {
                    None => Ok(plain(real)),
                    Some(error) => Err(error),
                },
                Err(e) if depth == 0 => failure = Some(SfeError::from_io(&e)),
                Err(_) => {}
            }
        }
        Err(outside())
    }
}
