use std::path::Path;

use sfe_core::growth::{Grown, Snapshot, record};
use tempfile::tempdir;

const DAY: i64 = 86_400_000;
const MB: u64 = 1 << 20;

fn snap(day: i64, dirs: &[(&str, u64)]) -> Snapshot {
    Snapshot { taken_ms: day * DAY, dirs: dirs.iter().map(|(p, s)| (p.to_string(), s * MB)).collect() }
}

#[test]
fn growth_is_measured_from_a_scan_at_least_a_day_old_and_names_the_deepest_folder() {
    let data = tempdir().unwrap();
    let root = Path::new(r"C:\gốc");
    assert_eq!(record(data.path(), root, snap(1, &[("", 100), ("a", 100)])), None);
    // Same day: do not compare yet and do not replace the previous baseline.
    assert_eq!(record(data.path(), root, snap(1, &[("", 500)])), None);
    let found = record(data.path(), root, snap(3, &[("", 1100), ("a", 100), ("b", 990), (r"b\c", 980), ("nhỏ", 10)])).unwrap();
    assert_eq!(found.since_ms, DAY);
    assert_eq!(found.items, [Grown { path: r"b\c".into(), size: 980 * MB, before: 0 }]);
    // Different roots have separate histories.
    assert_eq!(record(data.path(), Path::new(r"D:\khác"), snap(9, &[("", 1)])), None);
}

#[test]
fn a_parent_is_kept_when_no_single_child_explains_it_and_history_is_bounded() {
    let data = tempdir().unwrap();
    let root = Path::new(r"C:\x");
    record(data.path(), root, snap(1, &[("", 0), ("a", 0), ("b", 0)]));
    let found = record(data.path(), root, snap(2, &[("", 300), ("a", 150), ("b", 150)])).unwrap();
    assert_eq!(found.items.iter().map(|g| g.path.as_str()).collect::<Vec<_>>(), ["", "a", "b"]);
    for day in 3..30 {
        record(data.path(), root, snap(day, &[("", 1)]));
    }
    let file = std::fs::read_dir(data.path().join("growth")).unwrap().next().unwrap().unwrap().path();
    let kept: Vec<Snapshot> = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    assert_eq!(kept.len(), 8);
}
