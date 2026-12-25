//! Nhật ký thao tác file và cách hoàn tác.

use serde::{Deserialize, Serialize};

/// Dấu để biết một mục có bị đổi từ lúc thao tác xong không.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub dir: bool,
    pub size: u64,
    pub modified: u64,
    /// Thư mục: băm mọi mục con. File: 0.
    pub digest: u64,
}
