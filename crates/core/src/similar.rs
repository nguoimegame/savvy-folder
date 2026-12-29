//! Gom ảnh gần giống theo dấu vân (dHash): cùng cảnh chụp liên tiếp, bản đã nén hay đổi cỡ.

use std::cmp::Reverse;

/// Khác nhau tối đa chừng này bit trong 64 thì coi là gần giống.
const NEAR: u32 = 6;
/// Ảnh quá phẳng (một màu, gần trắng) cho dấu vân gần như toàn 0 hay 1, so chỉ ra nhầm.
const DETAIL: u32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Print {
    pub hash: u64,
    pub width: u32,
    pub height: u32,
}

/// Chênh sáng từ mức này trở xuống coi như bằng nhau: trên vùng phẳng, nén hay đổi cỡ làm bit nhảy ngẫu nhiên.
const FLAT: u8 = 2;

/// Dấu vân từ ảnh thu còn 9x8 điểm xám: mỗi bit là điểm bên trái có sáng hơn điểm kế bên không.
pub fn dhash(gray: &[u8; 72]) -> u64 {
    gray.chunks(9).flat_map(|row| row.windows(2)).fold(0, |hash, pair| hash << 1 | u64::from(pair[0] > pair[1].saturating_add(FLAT)))
}

/// Cùng cảnh thì cũng cùng tỉ lệ khung (sai 5% do làm tròn khi đổi cỡ).
fn same_shape(a: Print, b: Print) -> bool {
    let (x, y) = (u128::from(a.width) * u128::from(b.height), u128::from(b.width) * u128::from(a.height));
    x > 0 && y > 0 && x.abs_diff(y) * 20 <= x.max(y)
}

/// Các nhóm từ hai ảnh trở lên; mỗi nhóm là chỉ số trong `items`, tấm nên giữ (nhiều điểm ảnh nhất,
/// rồi file lớn nhất) đứng đầu. Mọi ảnh trong nhóm đều gần tấm đầu, nên không nối chuỗi ảnh khác nhau.
pub fn group(items: &[(Print, u64)]) -> Vec<Vec<usize>> {
    let plain = |p: Print| p.hash.count_ones() < DETAIL || p.hash.count_zeros() < DETAIL;
    let mut order: Vec<usize> = (0..items.len()).filter(|&i| !plain(items[i].0)).collect();
    order.sort_by_key(|&i| Reverse((u64::from(items[i].0.width) * u64::from(items[i].0.height), items[i].1)));
    let mut taken = vec![false; items.len()];
    let mut groups = Vec::new();
    for (at, &best) in order.iter().enumerate() {
        if taken[best] {
            continue;
        }
        let mine = items[best].0;
        let mut found = vec![best];
        for &other in &order[at + 1..] {
            let print = items[other].0;
            if !taken[other] && (print.hash ^ mine.hash).count_ones() <= NEAR && same_shape(mine, print) {
                taken[other] = true;
                found.push(other);
            }
        }
        if found.len() > 1 {
            groups.push(found);
        }
    }
    groups
}
