use sfe_core::error::ErrorCode;
use sfe_core::space::Filter;
use sfe_core::text::fold;
use unicode_normalization::UnicodeNormalization;

const NOW: i64 = 1_800_000_000_000;
const DAY: i64 = 86_400_000;

fn hit(filter: &str, name: &str, size: u64, age_days: i64) -> bool {
    Filter::parse(filter, NOW).unwrap().matches(name, size, NOW - age_days * DAY)
}

#[test]
fn brief_requirements() {
    assert!(hit("*.jpg;*.png", "A.PNG", 1, 0));
    assert!(!hit("*.jpg;*.png", "a.gif", 1, 0));
    assert!(!hit("*.jpg", "a.jpg.txt", 1, 0)); // pattern matches full name
    assert!(hit("anh ?.jpg", "Ảnh 1.jpg", 1, 0)); // accent-insensitive
    assert!(hit("hop dong", "Hợp đồng thuê.docx", 1, 0));
    assert!(!hit("|*.jpg", "a.jpg", 1, 0) && hit("|*.jpg", "a.png", 1, 0));
    assert!(hit(">1mb", "a", 1_048_577, 0) && !hit(">1mb", "a", 1_048_576, 0));
    assert!(hit("<500kb", "a", 511_999, 0));
    assert!(hit(">2years", "a", 1, 731) && !hit(">2years", "a", 1, 729)); // 365-day year, 30-day month
    assert!(hit("<3months", "a", 1, 89) && !hit("<3months", "a", 1, 91));
    assert!(hit("*.jpg;>1mb;<3months", "a.jpg", 2_000_000, 10));
    assert!(!hit("*.jpg;>1mb", "a.jpg", 10, 0));
    assert!(Filter::parse(" ; ", NOW).unwrap().is_empty());
    for bad in [">", ">5", ">5parsec", "|", ">-1mb"] {
        assert_eq!(Filter::parse(bad, NOW).unwrap_err().code, ErrorCode::Invalid);
    }
}

#[test]
fn default_and_empty_filter_match_everything() {
    let empty = Filter::default();
    assert!(empty.is_empty());
    assert!(empty.matches("anything.bin", 0, NOW));
    assert!(Filter::parse("", NOW).unwrap().is_empty());
    assert!(!Filter::parse("*.jpg", NOW).unwrap().is_empty());
}

#[test]
fn decimals_and_unit_variants() {
    assert!(hit(">1.5MB", "a", 1_572_865, 0));
    assert!(!hit(">1.5MB", "a", 1_572_864, 0));
    assert!(hit("<0.5kb", "a", 511, 0) && !hit("<0.5kb", "a", 512, 0));
    assert!(hit(">1byte", "a", 2, 0) && !hit(">1bytes", "a", 1, 0));
    assert!(hit(">1GB", "a", 1_073_741_825, 0));
    assert!(hit(">1Year", "a", 1, 366) && !hit(">1Year", "a", 1, 365));
    assert!(hit("<1Month", "a", 1, 29) && !hit("<1Month", "a", 1, 30));
    assert!(hit(">1week", "a", 1, 8) && !hit(">1weeks", "a", 1, 7));
    assert!(hit(">1day", "a", 1, 2) && !hit(">1days", "a", 1, 1));
    assert!(hit(">1.5days", "a", 1, 2) && !hit(">1.5days", "a", 1, 1));
    let f = Filter::parse(">1hour;<2hours", NOW).unwrap();
    assert!(f.matches("a", 1, NOW - 90 * 60_000));
    assert!(!f.matches("a", 1, NOW - 30 * 60_000));
    let f = Filter::parse(">1minute;<100seconds", NOW).unwrap();
    assert!(f.matches("a", 1, NOW - 80_000));
    assert!(!f.matches("a", 1, NOW - 50_000));
}

#[test]
fn combine_include_and_exclude_and_globs() {
    assert!(hit("*.jpg;|thumb*", "photo.jpg", 1, 0));
    assert!(!hit("*.jpg;|thumb*", "thumb_1.jpg", 1, 0));
    assert!(!hit("*.jpg;|thumb*", "photo.png", 1, 0));
    assert!(hit("*.jpg", "a.jpg.jpg", 1, 0));
    assert!(hit("*a*b*c", "xxaxxbxxc", 1, 0));
    assert!(!hit("*a*a*a*a*a*a*a*a*b", &"a".repeat(60), 1, 0));
    assert!(hit("anh ?", "Ảnh 9", 1, 0));
    assert!(!hit("anh ?", "Ảnh 10", 1, 0));
}

#[test]
fn matches_folds_identically_to_text_fold_for_nfc_and_nfd_vietnamese() {
    let cases = [
        ("Hợp đồng thuê.docx", true),
        ("Ảnh kỷ yếu 2026.JPG", true),
        ("Đặng Đức Đạt - Báo cáo quý 4.xlsx", true),
        ("Ước mơ của Ếch Ộp (bản cũ).txt", true),
        ("Nguyễn Thị Ánh Tuyết - Ặ Ệ Ộ Ợ Ự Ỹ.pdf", true),
        ("Đồ ăn & thức uống.md", true),
        ("Đen đan.txt", false),
        ("ASCII_Only-123.PNG", false),
    ];

    for (nfc, differs_in_nfd) in cases {
        let nfd: String = nfc.nfd().collect();
        assert_eq!(nfc != nfd, differs_in_nfd, "NFD check for {nfc}");

        let expected = fold(nfc);
        assert_eq!(expected, fold(&nfd), "text::fold mismatch for {nfc}");

        let contains = Filter::parse(&expected, NOW).unwrap();
        let exact_len = Filter::parse(&"?".repeat(expected.chars().count()), NOW).unwrap();
        let longer = Filter::parse(&format!("{expected}x"), NOW).unwrap();
        let glob_all = Filter::parse(&format!("{expected}*"), NOW).unwrap();

        for form in [nfc, nfd.as_str()] {
            assert!(contains.matches(form, 1, NOW), "contains failed for {form:?}");
            assert!(exact_len.matches(form, 1, NOW), "exact_len failed for {form:?}");
            assert!(glob_all.matches(form, 1, NOW), "glob_all failed for {form:?}");
            assert!(!longer.matches(form, 1, NOW), "longer unexpectedly matched {form:?}");
        }
    }

    let nfc_query = "*báo cáo*.xlsx";
    let nfd_query: String = nfc_query.nfd().collect();
    let nfc_name = "Đặng Đức Đạt - Báo cáo quý 4.xlsx";
    let nfd_name: String = nfc_name.nfd().collect();

    for query in [nfc_query, nfd_query.as_str()] {
        let f = Filter::parse(query, NOW).unwrap();
        assert!(f.matches(nfc_name, 1, NOW));
        assert!(!f.matches("a.txt", 1, NOW));
        assert!(f.matches(&nfd_name, 1, NOW));
        assert!(!f.matches("", 1, NOW));
    }
}

#[test]
fn invalid_syntax_reports_vietnamese_message() {
    let err = Filter::parse(">5parsec", NOW).unwrap_err();
    assert_eq!(err.code, ErrorCode::Invalid);
    assert_eq!(err.message, "Không hiểu điều kiện \">5parsec\". Ví dụ: *.jpg;>1mb;<3months");

    for bad in [
        "<",
        "||*.jpg",
        ">1,5mb",
        ">1.2.3mb",
        ">.mb",
        ">1.mb",
        "|>",
        "|>5parsec",
        "*.jpg>1mb",
        "bao cao >1mb",
        "*.jpg|*.tmp",
        "a<b",
        "\"a\"",
        "a:b",
        "a/b",
        "a\\b",
    ] {
        assert_eq!(Filter::parse(bad, NOW).unwrap_err().code, ErrorCode::Invalid, "{bad}");
    }
}
