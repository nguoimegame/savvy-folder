//! Groups similar images by perceptual hash (dHash): burst shots of the same scene, recompressed
//! or resized copies.

use std::cmp::Reverse;

/// Images differing by at most this many bits out of 64 are considered similar.
const NEAR: u32 = 6;
/// Overly flat images (solid color, near white) produce nearly all-0 or all-1 hashes,
/// causing false matches.
const DETAIL: u32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Print {
    pub hash: u64,
    pub width: u32,
    pub height: u32,
}

/// Brightness differences at or below this threshold count as equal: on flat areas, compression
/// or resizing flips bits randomly.
const FLAT: u8 = 2;

/// Hash from an image downscaled to 9x8 grayscale pixels: each bit indicates whether a pixel is
/// brighter than its right neighbor.
pub fn dhash(gray: &[u8; 72]) -> u64 {
    gray.chunks(9).flat_map(|row| row.windows(2)).fold(0, |hash, pair| hash << 1 | u64::from(pair[0] > pair[1].saturating_add(FLAT)))
}

/// Shots of the same scene share the same aspect ratio (within 5% for resize rounding).
fn same_shape(a: Print, b: Print) -> bool {
    let (x, y) = (u128::from(a.width) * u128::from(b.height), u128::from(b.width) * u128::from(a.height));
    x > 0 && y > 0 && x.abs_diff(y) * 20 <= x.max(y)
}

/// Groups of two or more images; each group holds indices into `items`, with the image to keep
/// (most pixels, then largest file) first. Every image in a group is close to the first, so
/// unrelated images are never chained together.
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
