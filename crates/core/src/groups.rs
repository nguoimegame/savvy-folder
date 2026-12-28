//! Nhóm các mục của một thư mục: theo tên, ngày sửa, loại hoặc dung lượng.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::listing::SortKey;
use crate::win::{local_date, local_midnight_ms};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    /// Nhóm theo loại thì là đuôi file (rỗng là thư mục hoặc file không đuôi); còn lại là chữ để hiện.
    pub label: String,
    pub count: u32,
}

const DAY: i64 = 86_400_000;
const DATES: [&str; 8] = [
    "Hôm nay",
    "Hôm qua",
    "Đầu tuần này",
    "Tuần trước",
    "Đầu tháng này",
    "Tháng trước",
    "Đầu năm nay",
    "Cũ hơn",
];
const SIZES: [&str; 8] = ["Thư mục", "Trống", "Rất nhỏ", "Nhỏ", "Vừa", "Lớn", "Rất lớn", "Khổng lồ"];

pub(crate) struct Grouper {
    by: SortKey,
    /// Mốc 0 giờ, từ `DATES[0]` tới `DATES[6]`.
    since: [i64; 7],
}

/// 0 là thứ Hai.
fn weekday(year: i32, month: u32, day: u32) -> i64 {
    const SHIFT: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let year = if month < 3 { year - 1 } else { year };
    let sunday_first = (year + year / 4 - year / 100 + year / 400 + SHIFT[month as usize - 1] + day as i32) % 7;
    i64::from((sunday_first + 6) % 7)
}

impl Grouper {
    pub(crate) fn new(by: SortKey, now: SystemTime) -> Self {
        let now = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let (year, month, day) = local_date(now);
        let midnight = |y, m, d| local_midnight_ms(y, m, d).unwrap_or(0);
        // Giữa trưa của ngày cần tới, để đổi giờ mùa hè không làm lệch sang ngày khác.
        let days_before = |from: i64, days: i64| {
            let (y, m, d) = local_date(from - days * DAY + DAY / 2);
            midnight(y, m, d)
        };
        let today = midnight(year, month, day);
        let week = days_before(today, weekday(year, month, day));
        let month_start = midnight(year, month, 1);
        let last_month =
            if month == 1 { midnight(year - 1, 12, 1) } else { midnight(year, month - 1, 1) };
        let since = [
            today,
            days_before(today, 1),
            week,
            days_before(week, 7),
            month_start,
            last_month,
            midnight(year, 1, 1),
        ];
        Self { by, since }
    }

    /// `(thứ hạng, chữ)`: so sánh được để xếp các nhóm.
    pub(crate) fn key<'a>(&self, folder: bool, folded: &'a str, ext: &'a str, size: u64, modified_ms: i64) -> (u64, &'a str) {
        match self.by {
            SortKey::Name => match folded.char_indices().next() {
                Some((_, c)) if c.is_numeric() => (0, ""),
                Some((_, c)) => (u64::from(u32::from(c)), &folded[..c.len_utf8()]),
                None => (0, ""),
            },
            SortKey::Type => (u64::from(!folder), ext),
            SortKey::Size => {
                let rank = match size {
                    _ if folder => 0,
                    0 => 1,
                    1..=16_383 => 2,
                    16_384..=1_048_575 => 3,
                    1_048_576..=134_217_727 => 4,
                    134_217_728..=1_073_741_823 => 5,
                    1_073_741_824..=4_294_967_295 => 6,
                    _ => 7,
                };
                (rank, "")
            }
            SortKey::Modified | SortKey::Created => {
                let rank = self.since.iter().position(|&from| modified_ms >= from).unwrap_or(7);
                (rank as u64, "")
            }
            // Không gom nhóm theo thuộc tính (xem `Listing`).
            SortKey::Dimensions | SortKey::Author => (0, ""),
        }
    }

    /// Đếm các khóa giống nhau đứng liền nhau.
    pub(crate) fn count<'a>(&self, keys: impl Iterator<Item = (u64, &'a str)>) -> Vec<Group> {
        let mut groups: Vec<Group> = Vec::new();
        let mut last = None;
        for key in keys {
            if last == Some(key) {
                groups.last_mut().expect("nhóm đang đếm").count += 1;
                continue;
            }
            last = Some(key);
            let (rank, text) = key;
            let label = match self.by {
                SortKey::Name if text.is_empty() => "0 – 9".to_string(),
                SortKey::Name => text.to_uppercase(),
                SortKey::Type => text.to_string(),
                SortKey::Size => SIZES[rank as usize].to_string(),
                SortKey::Modified | SortKey::Created => DATES[rank as usize].to_string(),
                SortKey::Dimensions | SortKey::Author => String::new(),
            };
            groups.push(Group { label, count: 1 });
        }
        groups
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays_count_from_monday() {
        assert_eq!(weekday(2026, 12, 28), 0);
        assert_eq!(weekday(2026, 1, 1), 3);
        assert_eq!(weekday(2024, 2, 29), 3);
    }
}
