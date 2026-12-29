use std::path::PathBuf;

use sfe_core::destinations::{Habit, decline, habits, record, suggest};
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

#[test]
fn moves_repeated_on_several_occasions_become_a_habit() {
    let d = tempdir().unwrap();
    let data = d.path().join("data");
    let [from, bills, books] = ["tải", "Hóa đơn", "Sách"].map(|n| d.path().join(n));
    for dir in [&from, &bills, &books] {
        std::fs::create_dir(dir).unwrap();
    }
    let moved = |to: &PathBuf, name: &str| (from.join(name), to.join(name));
    // Mười file một lần chưa phải thói quen.
    let many: Vec<_> = (0..10).map(|n| moved(&bills, &format!("{n}.pdf"))).collect();
    record(&data, &many, 0);
    assert!(habits(&data, &from, 0).is_empty());
    record(&data, &[moved(&bills, "a.PDF"), moved(&bills, "a.jpg")], DAY);
    record(&data, &[moved(&bills, "b.pdf")], 2 * DAY);
    let one = Habit { exts: vec!["pdf".into()], dest: bills.to_string_lossy().into_owned(), files: 12, times: 3 };
    assert_eq!(habits(&data, &from, 2 * DAY), [one]);
    assert!(habits(&data, &bills, 2 * DAY).is_empty());
    assert!(habits(&data, &from, 200 * DAY).is_empty());
    // Hai loại về cùng một chỗ là một gợi ý.
    record(&data, &[moved(&bills, "c.jpg")], 3 * DAY);
    record(&data, &[moved(&bills, "d.jpg")], 4 * DAY);
    assert_eq!(habits(&data, &from, 4 * DAY)[0].exts, ["jpg", "pdf"]);
    // PDF bắt đầu đi nhiều nơi thì đuôi file không còn quyết định được.
    let read: Vec<_> = (0..9).map(|n| moved(&books, &format!("s{n}.pdf"))).collect();
    record(&data, &read, 5 * DAY);
    assert_eq!(habits(&data, &from, 5 * DAY)[0].exts, ["jpg"]);
    decline(&data, &from, &bills, &["jpg".into()]);
    assert!(habits(&data, &from, 5 * DAY).is_empty());
    // Từ chối luật không ảnh hưởng "Chuyển đến".
    assert_eq!(suggest(&data, &[from.join("e.jpg")], &from, 5 * DAY), [bills]);
}

#[test]
fn history_written_by_the_previous_version_is_kept() {
    let d = tempdir().unwrap();
    let data = d.path().join("data");
    let [from, to] = ["tải", "đích"].map(|n| d.path().join(n));
    for dir in [&data, &from, &to] {
        std::fs::create_dir(dir).unwrap();
    }
    let old = serde_json::json!([{ "ext": "pdf", "folder": to, "count": 9, "last_ms": 0 }]);
    std::fs::write(data.join("moves.json"), old.to_string()).unwrap();
    assert_eq!(suggest(&data, &[from.join("a.pdf")], &from, 0), [to.clone()]);
    record(&data, &[(from.join("a.pdf"), to.join("a.pdf"))], 0);
    assert_eq!(suggest(&data, &[from.join("a.pdf")], &from, 0), [to]);
    assert!(habits(&data, &from, 0).is_empty());
}
