//! Phía tiến trình phụ: đọc yêu cầu từ stdin, trả lời qua stdout, mỗi thứ một dòng JSON.

use std::io::{BufRead, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;
use sfe_core::error::{ErrorCode, SfeError};

/// Yêu cầu duy nhất của các chế độ chạy một việc rồi thoát.
pub(crate) fn request<T: DeserializeOwned>() -> Result<T, SfeError> {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|e| SfeError::from_io(&e))?;
    parse(&line)
}

pub(crate) fn parse<T: DeserializeOwned>(line: &str) -> Result<T, SfeError> {
    serde_json::from_str(line).map_err(|e| SfeError::new(ErrorCode::Invalid, e.to_string()))
}

/// Gửi ngay từng kết quả. Lỗi nghĩa là app đã đóng, không còn ai nhận.
pub(crate) fn reply(value: &impl Serialize) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, value)?;
    out.write_all(b"\n")?;
    out.flush()
}
