use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    NotFound,
    AccessDenied,
    DriveGone,
    CloudOnly,
    OutsideScope,
    Disabled,
    TooLarge,
    Unsupported,
    /// Archive requires a password, or the password is wrong.
    Password,
    /// User clicked Cancel.
    Cancelled,
    Invalid,
    /// A website is open that closing the app would cut off.
    PagesOpen,
    Io,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SfeError {
    pub code: ErrorCode,
    pub message: String,
}

impl SfeError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }

    pub fn from_io(e: &std::io::Error) -> Self {
        use std::io::ErrorKind;
        // ERROR_NOT_READY, ERROR_BAD_NETPATH, ERROR_BAD_NET_NAME, ERROR_DEVICE_NOT_CONNECTED
        if matches!(e.raw_os_error(), Some(21 | 53 | 67 | 1167)) {
            return Self::new(ErrorCode::DriveGone, "Ổ đĩa hoặc thư mục mạng không còn kết nối.");
        }
        match e.kind() {
            ErrorKind::NotFound => Self::new(ErrorCode::NotFound, "Không tìm thấy thư mục hoặc file."),
            ErrorKind::PermissionDenied => {
                Self::new(ErrorCode::AccessDenied, "Bạn không có quyền mở thư mục này.")
            }
            ErrorKind::NotADirectory => Self::new(ErrorCode::Invalid, "Đây không phải thư mục."),
            _ => Self::new(ErrorCode::Io, format!("Không đọc được: {e}")),
        }
    }
}

impl std::fmt::Display for SfeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SfeError {}
