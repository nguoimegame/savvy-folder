//! Flags pictures that are out of focus or underexposed, from a reduced grayscale copy.
//!
//! Thresholds were chosen on the Windows wallpapers, sharp and artificially blurred or darkened.
//! They lean towards missing a bad picture rather than accusing a good one.

/// Longest side of the copy to measure. Pictures are never enlarged.
pub const SIDE: u32 = 512;
/// Below this, there are too few pixels to tell soft from small.
const JUDGED: u32 = 256;
const BLOCK: usize = 32;
/// Edge strength relative to contrast, squared.
const SOFT: f32 = 0.0012;
/// Nearly uniform pictures have no edges to judge.
const PLAIN: u8 = 16;
/// Even the bright parts are darker than this (0 to 255).
const DIM: u8 = 64;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Look {
    pub width: u32,
    pub height: u32,
    /// Edge strength in the sharpest part of the picture; `None` when it cannot be judged.
    pub sharp: Option<f32>,
    /// Brightness that 95% of the pixels stay below.
    pub bright: u8,
}

impl Look {
    pub fn dark(&self) -> bool {
        self.bright < DIM
    }

    /// Dark pictures have faint edges even when in focus, so they are only reported as dark.
    pub fn blurry(&self) -> bool {
        !self.dark() && self.sharp.is_some_and(|sharp| sharp < SOFT)
    }
}

/// Size of the copy to measure for a picture of this size.
pub fn reduced(width: u32, height: u32) -> (u32, u32) {
    let long = width.max(height).max(1);
    if long <= SIDE {
        return (width.max(1), height.max(1));
    }
    let scale = |side: u32| ((u64::from(side) * u64::from(SIDE) / u64::from(long)) as u32).max(1);
    (scale(width), scale(height))
}

/// Measures a picture of `width` x `height` from its copy `gray`, `across` pixels per row.
/// `None` if the copy is empty.
pub fn look(gray: &[u8], across: usize, width: u32, height: u32) -> Option<Look> {
    if gray.is_empty() || across == 0 {
        return None;
    }
    let mut counts = [0usize; 256];
    for &pixel in gray {
        counts[pixel as usize] += 1;
    }
    let below = |percent: usize| {
        let mut seen = 0;
        counts.iter().position(|count| {
            seen += count;
            seen * 100 >= gray.len() * percent
        })
    };
    let (low, bright) = (below(5)? as u8, below(95)? as u8);
    let spread = bright - low;
    let judged = width.max(height) >= JUDGED && spread >= PLAIN;
    let sharp = judged.then(|| edges(gray, across)).flatten().map(|edges| edges / (f32::from(spread) * f32::from(spread)));
    Some(Look { width, height, sharp, bright })
}

/// Variance of the Laplacian in the sharpest tenth of blocks: a sharp subject counts even when the
/// background is soft.
fn edges(gray: &[u8], across: usize) -> Option<f32> {
    let down = gray.len() / across;
    let at = |x: usize, y: usize| f32::from(gray[y * across + x]);
    let mut blocks = Vec::new();
    for top in (1..).step_by(BLOCK).take_while(|top| top + BLOCK < down) {
        for left in (1..).step_by(BLOCK).take_while(|left| left + BLOCK < across) {
            let (mut sum, mut squares) = (0f32, 0f32);
            for y in top..top + BLOCK {
                for x in left..left + BLOCK {
                    let edge = at(x - 1, y) + at(x + 1, y) + at(x, y - 1) + at(x, y + 1) - 4.0 * at(x, y);
                    sum += edge;
                    squares += edge * edge;
                }
            }
            let count = (BLOCK * BLOCK) as f32;
            blocks.push(squares / count - (sum / count).powi(2));
        }
    }
    blocks.sort_by(f32::total_cmp);
    blocks.get(blocks.len() * 9 / 10).copied()
}
