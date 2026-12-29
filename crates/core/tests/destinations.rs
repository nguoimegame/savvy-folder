use std::path::PathBuf;

use sfe_core::destinations::{record, suggest};
use tempfile::tempdir;

const DAY: i64 = 86_400_000;

#[test]
fn folders_used_often_and_recently_for_the_same_kind_come_first() {
    let d = tempdir().unwrap();
    let data = d.path().join("data");
    let dirs: Vec<PathBuf> = ["a", "b", "c", "e", "tải"].iter().map(|n| d.path().join(n)).collect();
    dirs.iter().for_each(|dir| std::fs::create_dir(dir).unwrap());
    let [a, b, c, e, from] = &dirs[..] else { unreachable!() };
    let moved = |to: &PathBuf, name: &str| (from.join(name), to.join(name));
    // `a` nhiều lần nhưng đã lâu; `b` mới; `c` cho loại khác; `e` không còn.
    record(&data, &[moved(a, "1.pdf"), moved(a, "2.pdf")], 0);
    record(&data, &[moved(b, "3.PDF"), moved(c, "x.jpg"), moved(e, "4.pdf"), moved(e, "5.pdf"), moved(e, "6.pdf")], 300 * DAY);
    record(&data, &[(from.join("cũ.pdf"), from.join("mới.pdf"))], 300 * DAY);
    std::fs::remove_dir(e).unwrap();
    let file = [from.join("mới.pdf")];
    assert_eq!(suggest(&data, &file, from, 300 * DAY), [b.clone(), a.clone()]);
    assert_eq!(suggest(&data, &file, b, 300 * DAY), [a.clone()]);
    assert!(suggest(&data, &[from.join("y.zip")], from, 300 * DAY).is_empty());
}
