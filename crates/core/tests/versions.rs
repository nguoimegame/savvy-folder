use sfe_core::versions::{diff_lines, group, stem};

#[test]
fn version_suffixes_are_cut_but_the_name_itself_is_kept() {
    for name in ["Báo cáo", "Báo cáo v2", "Báo_cáo_final (1)", "báo cáo - Copy (2)", "Báo cáo - bản sao", "Báo cáo 2024-03-05", "Báo cáo 05.03.2024", "Báo cáo_20240305", "Báo cáo v1.2 cuối", "Báo cáo lần 2"] {
        assert_eq!(stem(name), "báo cáo", "{name}");
    }
    assert_eq!(stem("Hợp đồng 15"), "hợp đồng 15");
    assert_eq!(stem("final"), "final");
    assert_eq!(stem("Kế hoạch 2024"), "kế hoạch 2024");
    assert_eq!(stem("video"), "video");
    assert_eq!(stem("(1)"), "(1)");
    assert_eq!(stem("---"), "---");
}

#[test]
fn files_group_by_name_and_extension_newest_first() {
    let files = [("a.docx", 1), ("a v2.docx", 9), ("a.pdf", 5), ("b.docx", 3), ("a (1).DOCX", 4)];
    assert_eq!(group(&files), [vec![1, 4, 0]]);
}

#[test]
fn only_changed_lines_and_their_neighbours_are_shown() {
    let old = "1\n2\n3\n4\n5\n6\n7\n8";
    let new = "1\n2\n3\n4\nNĂM\n6\n7\n8";
    let (lines, cut) = diff_lines(old, new);
    let shown: Vec<String> = lines.iter().map(|l| format!("{}{}", l.mark, l.text)).collect();
    assert_eq!(shown, ["…", " 3", " 4", "-5", "+NĂM", " 6", " 7", "…"]);
    assert!(!cut);
    assert!(diff_lines(old, old).0.is_empty());
    assert!(diff_lines(&"x\n".repeat(2001), "x").1);
}
