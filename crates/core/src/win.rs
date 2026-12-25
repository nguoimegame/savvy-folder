//! Hằng số và chuyển đổi từ API của Windows.

pub(crate) const ATTR_HIDDEN: u32 = 0x2;
pub(crate) const ATTR_DIRECTORY: u32 = 0x10;

/// Đổi FILETIME (100 ns từ năm 1601) sang mili giây Unix.
pub(crate) fn unix_ms(filetime: u64) -> i64 {
    (filetime / 10_000) as i64 - 11_644_473_600_000
}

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
