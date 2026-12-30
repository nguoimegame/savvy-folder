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
    // `a` used many times but old; `b` is recent; `c` is for another type; `e` no longer exists.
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
    // Moving ten files once does not constitute a habit.
    let many: Vec<_> = (0..10).map(|n| moved(&bills, &format!("{n}.pdf"))).collect();
    record(&data, &many, 0);
    assert!(habits(&data, &from, 0, |_| false).is_empty());
    record(&data, &[moved(&bills, "a.PDF"), moved(&bills, "a.jpg")], DAY);
    record(&data, &[moved(&bills, "b.pdf")], 2 * DAY);
    let one = Habit { exts: vec!["pdf".into()], dest: bills.to_string_lossy().into_owned(), files: 12, times: 3 };
    assert_eq!(habits(&data, &from, 2 * DAY, |_| false), [one]);
    assert!(habits(&data, &bills, 2 * DAY, |_| false).is_empty());
    assert!(habits(&data, &from, 200 * DAY, |_| false).is_empty());
    // Two types going to the same destination form a single suggestion.
    record(&data, &[moved(&bills, "c.jpg")], 3 * DAY);
    record(&data, &[moved(&bills, "d.jpg")], 4 * DAY);
    assert_eq!(habits(&data, &from, 4 * DAY, |_| false)[0].exts, ["jpg", "pdf"]);
    // Once PDFs go to multiple destinations, the extension alone is no longer decisive.
    let read: Vec<_> = (0..9).map(|n| moved(&books, &format!("s{n}.pdf"))).collect();
    record(&data, &read, 5 * DAY);
    assert_eq!(habits(&data, &from, 5 * DAY, |_| false)[0].exts, ["jpg"]);
    decline(&data, &from, &bills, &["jpg".into()]);
    assert!(habits(&data, &from, 5 * DAY, |_| false).is_empty());
    // Dismissing a rule does not affect "Move to".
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
    assert!(habits(&data, &from, 0, |_| false).is_empty());
}

#[test]
fn a_habit_only_covers_plain_extensions_that_have_no_rule_yet() {
    let d = tempdir().unwrap();
    let data = d.path().join("data");
    let [from, to] = ["tải", "đích"].map(|n| d.path().join(n));
    for dir in [&from, &to] {
        std::fs::create_dir(dir).unwrap();
    }
    let moved = |name: &str| (from.join(name), to.join(name));
    for day in 0..3 {
        // Turning `pdf cũ` into a rule would mistakenly match every PDF file.
        record(&data, &[moved("a.pdf cũ"), moved("a.jpg"), moved("b.jpg"), moved("a.png")], day * DAY);
    }
    let found = habits(&data, &from, 2 * DAY, |ext| ext == "jpg");
    // Count only reflects the remaining type, excluding types already covered by a rule.
    assert_eq!(found, [Habit { exts: vec!["png".into()], dest: to.to_string_lossy().into_owned(), files: 3, times: 3 }]);
}
