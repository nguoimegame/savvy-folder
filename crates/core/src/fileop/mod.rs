//! Lệnh thao tác file, kết quả của chúng và luật đặt tên. Việc chạy lệnh nằm ở `sfe-shell`.

mod journal;
mod wire;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use journal::{Journal, Stamp, Undo, plan_undo, stamp, stamp_moved};

use crate::error::{ErrorCode, SfeError};
use crate::path::{exact, is_ambiguous, key, same_place};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveItem {
    #[serde(with = "wire")]
    pub from: PathBuf,
    #[serde(with = "wire")]
    pub to_dir: PathBuf,
    /// Tên mới ở đích; `None` thì giữ tên.
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileOp {
    Rename {
        #[serde(with = "wire")]
        path: PathBuf,
        name: String,
    },
    NewFolder {
        #[serde(with = "wire")]
        dir: PathBuf,
        name: String,
    },
    NewFile {
        #[serde(with = "wire")]
        dir: PathBuf,
        name: String,
    },
    Delete {
        #[serde(with = "wire::list")]
        paths: Vec<PathBuf>,
    },
    /// Xóa vĩnh viễn, không qua Thùng rác. App phải hỏi người dùng trước khi gửi lệnh này.
    Destroy {
        #[serde(with = "wire::list")]
        paths: Vec<PathBuf>,
    },
    Copy {
        #[serde(with = "wire::list")]
        paths: Vec<PathBuf>,
        #[serde(with = "wire")]
        dest: PathBuf,
        /// Trùng tên thì tạo bản sao tên mới thay vì hỏi.
        keep_both: bool,
    },
    Move {
        items: Vec<MoveItem>,
    },
    /// File mới chép từ một file mẫu.
    Template {
        #[serde(with = "wire")]
        from: PathBuf,
        #[serde(with = "wire")]
        dir: PathBuf,
        name: String,
    },
}

/// Một việc Windows báo đã làm xong.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Done {
    Renamed {
        #[serde(with = "wire")]
        from: PathBuf,
        #[serde(with = "wire")]
        to: PathBuf,
        stamp: Stamp,
    },
    Created {
        #[serde(with = "wire")]
        path: PathBuf,
        stamp: Stamp,
    },
    Copied {
        #[serde(with = "wire")]
        to: PathBuf,
        stamp: Stamp,
        replaced: bool,
    },
    Moved {
        #[serde(with = "wire")]
        from: PathBuf,
        #[serde(with = "wire")]
        to: PathBuf,
        stamp: Stamp,
        replaced: bool,
    },
    Deleted {
        #[serde(with = "wire")]
        from: PathBuf,
        /// Chỗ trong Thùng rác; `None`: đã xóa vĩnh viễn.
        #[serde(with = "wire::opt")]
        bin: Option<PathBuf>,
    },
}

impl FileOp {
    /// Các mục sẽ rời chỗ cũ khi lệnh xong. Chép và tạo mới không động tới mục nào đang có.
    pub fn leaving(&self) -> Vec<&Path> {
        match self {
            FileOp::Rename { path, .. } => vec![path],
            FileOp::Delete { paths } | FileOp::Destroy { paths } => paths.iter().map(PathBuf::as_path).collect(),
            FileOp::Move { items } => items.iter().map(|item| item.from.as_path()).collect(),
            FileOp::NewFolder { .. } | FileOp::NewFile { .. } | FileOp::Copy { .. } | FileOp::Template { .. } => Vec::new(),
        }
    }
}

impl Done {
    /// Mục đã rời chỗ này; `None` với mục mới tạo hay bản chép.
    pub fn left(&self) -> Option<&Path> {
        match self {
            Done::Renamed { from, .. } | Done::Moved { from, .. } | Done::Deleted { from, .. } => Some(from),
            Done::Created { .. } | Done::Copied { .. } => None,
        }
    }

    /// Chỗ một việc để lại kết quả (với Xóa: chỗ nó từng nằm).
    pub fn result(&self) -> &Path {
        match self {
            Done::Renamed { to, .. } | Done::Copied { to, .. } | Done::Moved { to, .. } => to,
            Done::Created { path, .. } => path,
            Done::Deleted { from, .. } => from,
        }
    }

    /// Đã ghi đè lên một mục có sẵn.
    pub fn replaced(&self) -> bool {
        matches!(self, Done::Copied { replaced: true, .. } | Done::Moved { replaced: true, .. })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Report {
    pub done: Vec<Done>,
    pub aborted: bool,
    pub error: Option<SfeError>,
}

/// Tên người dùng gõ có dùng làm tên file được không.
pub fn check_name(name: &str) -> Result<(), SfeError> {
    let bad = |why: &str| Err(SfeError::new(ErrorCode::Invalid, why));
    if name.trim().is_empty() {
        return bad("Tên không được để trống.");
    }
    if name.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c)) {
        return bad("Tên không được chứa ký tự \\ / : * ? \" < > |");
    }
    if name == "." || name == ".." || is_ambiguous(Path::new(name)) {
        return bad("Windows không cho dùng tên này.");
    }
    Ok(())
}

/// Tên chưa dùng trong `dir`: `base.ext`, rồi `base (2).ext`…
pub fn free_name(dir: &Path, base: &str, ext: &str) -> String {
    let taken = |name: &str| exact(&dir.join(name)).symlink_metadata().is_ok();
    let mut name = format!("{base}{ext}");
    let mut n = 1;
    while taken(&name) {
        n += 1;
        name = format!("{base} ({n}){ext}");
    }
    name
}

/// Đổi tên nhiều mục một lần như File Explorer: `base (1)`, `base (2)`… mỗi file giữ đuôi của nó.
pub fn plan_rename_many(paths: &[PathBuf], base: &str) -> Vec<FileOp> {
    let mut n = 0;
    paths
        .iter()
        .map(|path| {
            let ext = path.extension().filter(|_| !exact(path).is_dir()).map(|e| format!(".{}", e.to_string_lossy()));
            let name = loop {
                n += 1;
                let name = format!("{base} ({n}){}", ext.as_deref().unwrap_or(""));
                if exact(&path.with_file_name(&name)).symlink_metadata().is_err() {
                    break name;
                }
            };
            FileOp::Rename { path: path.clone(), name }
        })
        .collect()
}

/// Đổi tên từng mục thành tên riêng của nó; mục giữ nguyên tên thì bỏ qua. Không nhận tên đang
/// có người dùng, kể cả bởi một mục khác trong cùng lượt: đổi chỗ hai tên dễ làm mất file.
pub fn plan_rename_list(paths: &[PathBuf], names: &[String]) -> Result<Vec<FileOp>, SfeError> {
    let refuse = |message: String| SfeError::new(ErrorCode::Invalid, message);
    if paths.len() != names.len() {
        return Err(refuse("Số tên mới không khớp số mục.".into()));
    }
    let mut taken = std::collections::HashSet::new();
    let mut ops = Vec::new();
    for (path, name) in paths.iter().zip(names) {
        check_name(name)?;
        let new = path.with_file_name(name);
        if !taken.insert(key(&new)) {
            return Err(refuse(format!("Hai mục cùng tên “{name}”.")));
        }
        if path.file_name().is_some_and(|old| old == name.as_str()) {
            continue;
        }
        if !same_place(&new, path) && exact(&new).symlink_metadata().is_ok() {
            return Err(refuse(format!("Đã có “{name}” trong thư mục.")));
        }
        ops.push(FileOp::Rename { path: path.clone(), name: name.clone() });
    }
    Ok(ops)
}

/// Bỏ những đường dẫn nằm trong một đường dẫn khác cùng danh sách: thư mục đã mang chúng theo.
/// Đưa cả hai cho Windows thì nó làm hai việc rời nhau, hoặc mở hộp thoại lỗi.
pub fn outermost(paths: &[PathBuf]) -> Vec<PathBuf> {
    let keys: Vec<String> = paths.iter().map(|p| key(p)).collect();
    let inside = |key: &str| keys.iter().any(|dir| key.strip_prefix(dir.as_str()).is_some_and(|rest| rest.starts_with('\\')));
    paths.iter().zip(&keys).filter(|(_, key)| !inside(key)).map(|(p, _)| p.clone()).collect()
}

/// Lệnh cho một lần Dán. Cắt rồi dán vào chính thư mục đó thì không làm gì; chép thì tạo bản sao.
pub fn plan_paste(paths: Vec<PathBuf>, dest: &Path, cut: bool) -> Vec<FileOp> {
    let (same, other): (Vec<_>, Vec<_>) =
        paths.into_iter().partition(|p| p.parent().is_some_and(|dir| same_place(dir, dest)));
    let mut ops = Vec::new();
    if cut {
        if !other.is_empty() {
            let items = other.into_iter().map(|from| MoveItem { from, to_dir: dest.into(), name: None }).collect();
            ops.push(FileOp::Move { items });
        }
        return ops;
    }
    for (paths, keep_both) in [(other, false), (same, true)] {
        if !paths.is_empty() {
            ops.push(FileOp::Copy { paths, dest: dest.into(), keep_both });
        }
    }
    ops
}
