use sfe_core::similar::{Print, dhash, group};

fn print(hash: u64, width: u32, height: u32) -> Print {
    Print { hash, width, height }
}

const SCENE: u64 = 0x0f0f_3355_aaaa_00ff;

#[test]
fn near_prints_of_the_same_shape_group_with_the_biggest_first() {
    let items = [
        (print(SCENE ^ 0b101, 800, 600), 10),
        (print(SCENE, 4000, 3000), 90),
        (print(!SCENE, 4000, 3000), 90),
        (print(SCENE, 600, 800), 50),
        (print(SCENE, 4000, 3000), 95),
    ];
    assert_eq!(group(&items), [vec![4, 1, 0]]);
}

#[test]
fn flat_pictures_are_left_alone_and_chains_do_not_merge() {
    assert!(group(&[(print(0, 10, 10), 1), (print(0, 10, 10), 1)]).is_empty());
    // Middle image is close to both, but the ends differ by 12 bits: do not merge them into one group.
    let (a, b, c) = (SCENE, SCENE ^ 0x3f, SCENE ^ 0xfff);
    let groups = group(&[(print(a, 30, 30), 1), (print(b, 20, 20), 1), (print(c, 10, 10), 1)]);
    assert_eq!(groups, [vec![0, 1]]);
}

#[test]
fn the_print_reads_brightness_steps_row_by_row() {
    let mut gray = [0u8; 72];
    gray[0] = 200;
    assert_eq!(dhash(&gray), 1 << 63);
    assert_eq!(dhash(&[7; 72]), 0);
    let mut noisy = [100u8; 72];
    noisy[0] = 102;
    assert_eq!(dhash(&noisy), 0);
}
