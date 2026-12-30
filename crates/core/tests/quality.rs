use sfe_core::quality::{look, reduced};

const SIDE: usize = 512;

/// Checkerboard with cells of 16 pixels, softened by averaging `radius` pixels each way.
fn board(radius: usize, low: u8, high: u8) -> Vec<u8> {
    let sharp = |x: usize, y: usize| if (x / 16 + y / 16).is_multiple_of(2) { high } else { low };
    let mean = |values: &mut dyn Iterator<Item = u8>| {
        let (sum, count) = values.fold((0u32, 0u32), |(sum, count), v| (sum + u32::from(v), count + 1));
        (sum / count) as u8
    };
    let near = |at: usize| at.saturating_sub(radius)..=(at + radius).min(SIDE - 1);
    let rows: Vec<u8> = (0..SIDE * SIDE).map(|i| mean(&mut near(i % SIDE).map(|x| sharp(x, i / SIDE)))).collect();
    (0..SIDE * SIDE).map(|i| mean(&mut near(i / SIDE).map(|y| rows[y * SIDE + i % SIDE]))).collect()
}

#[test]
fn sharp_soft_and_dark_pictures_are_told_apart() {
    let sharp = look(&board(0, 40, 200), SIDE, 4000, 4000).unwrap();
    assert!(!sharp.blurry() && !sharp.dark(), "{sharp:?}");
    let dark = look(&board(0, 2, 30), SIDE, 4000, 4000).unwrap();
    assert!(dark.dark() && !dark.blurry(), "{dark:?}");
    // A smooth ramp has contrast but no edges.
    let ramp: Vec<u8> = (0..SIDE * SIDE).map(|i| (i % SIDE / 2) as u8).collect();
    let soft = look(&ramp, SIDE, 4000, 4000).unwrap();
    assert!(soft.blurry(), "{soft:?}");
}

#[test]
fn a_sharp_subject_on_a_soft_background_is_not_blurry() {
    let mut picture: Vec<u8> = (0..SIDE * SIDE).map(|i| (i % SIDE / 2) as u8).collect();
    let board = board(0, 40, 200);
    for y in 0..SIDE / 2 {
        for x in 0..SIDE / 2 {
            picture[y * SIDE + x] = board[y * SIDE + x];
        }
    }
    assert!(!look(&picture, SIDE, 4000, 4000).unwrap().blurry());
}

#[test]
fn small_or_plain_pictures_are_not_called_blurry() {
    let ramp: Vec<u8> = (0..100 * 100).map(|i| (i % 100 * 2) as u8).collect();
    assert!(!look(&ramp, 100, 100, 100).unwrap().blurry());
    assert!(!look(&vec![200; SIDE * SIDE], SIDE, 4000, 4000).unwrap().blurry());
    assert_eq!(look(&[], 0, 0, 0), None);
}

#[test]
fn copies_keep_their_shape_and_are_never_enlarged() {
    assert_eq!(reduced(4000, 3000), (512, 384));
    assert_eq!(reduced(300, 200), (300, 200));
    assert_eq!(reduced(100_000, 10), (512, 1));
}
