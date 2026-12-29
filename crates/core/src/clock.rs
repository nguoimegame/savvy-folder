//! Giờ tính bằng mili giây Unix, đơn vị chung của lõi và giao diện.

use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Đổi FILETIME (100 ns từ năm 1601) sang mili giây Unix.
pub(crate) fn unix_ms(filetime: u64) -> i64 {
    (filetime / 10_000) as i64 - 11_644_473_600_000
}

/// Lúc sửa gần nhất. Giờ trước 1970 (ổ không ghi giờ) thì là 0.
pub fn modified_ms(meta: &Metadata) -> i64 {
    unix_ms(meta.last_write_time()).max(0)
}

pub use crate::win::local_date;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_ms_converts_filetime() {
        assert_eq!(unix_ms(116_444_736_000_000_000), 0);
        assert_eq!(unix_ms(0), -11_644_473_600_000);
        assert_eq!(unix_ms(125_963_012_960_000_000), 951_827_696_000);
    }
}
