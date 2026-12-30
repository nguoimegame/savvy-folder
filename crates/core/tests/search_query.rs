use sfe_core::error::ErrorCode;
use sfe_core::search::{Item, Query};
use sfe_core::text::fold;

const NOW: i64 = 1_800_000_000_000;
const DAY: i64 = 86_400_000;

fn parse(text: &str) -> Query {
    Query::parse(text, NOW).unwrap_or_else(|e| panic!("{text}: {}", e.message))
}

/// `path` has the form `folder\name`, relative to the searched folder.
fn hit_path(query: &str, path: &str) -> bool {
    let path = fold(path);
    let name = path.rsplit('\\').next().unwrap();
    parse(query).matches(&Item { name, path: &|| path.clone(), size: 1, modified_ms: NOW, folder: false })
}

fn hit(query: &str, name: &str, size: u64, age_days: i64, folder: bool) -> bool {
    let name = fold(name);
    let item = Item {
        name: &name,
        path: &|| panic!("câu không có \\ thì không được ghép đường dẫn"),
        size,
        modified_ms: NOW - age_days * DAY,
        folder,
    };
    parse(query).matches(&item)
}

#[test]
fn words_match_in_any_order_without_accents() {
    assert!(hit("ke hoach", "Hoạch định kế.docx", 1, 0, false));
    assert!(!hit("\"ke hoach\"", "Hoạch định kế.docx", 1, 0, false));
    assert!(hit("\"ke hoach\"", "Kế hoạch 2026.docx", 1, 0, false));
    assert!(hit("KẾ", "ke.txt", 1, 0, false));
    // Unclosed quote extends to the end of the query.
    assert!(hit("\"ke ho", "Kế hoạch.txt", 1, 0, false));
    assert!(!hit("\"ke ho", "ho ke.txt", 1, 0, false));
}

#[test]
fn or_binds_before_and() {
    assert!(hit(".doc|.pdf", "a.pdf", 1, 0, false));
    assert!(hit("bao cao .doc | .pdf", "báo cáo.pdf", 1, 0, false));
    assert!(!hit("bao cao .doc | .pdf", "khác.pdf", 1, 0, false));
    assert!(!hit("bao cao .doc | .pdf", "báo cáo.txt", 1, 0, false));
    // An incomplete clause does not pull the following clause into the preceding group.
    assert!(!hit("bao size: | .pdf", "khác.pdf", 1, 0, false));
}

#[test]
fn not_excludes() {
    assert!(!hit("bao !nhap", "bao cao nháp.txt", 1, 0, false));
    assert!(hit("bao !nhap", "bao cao.txt", 1, 0, false));
    assert!(hit("\"!quan trong\"", "!Quan trọng.txt", 1, 0, false));
    assert!(!hit("!file:abc", "abc", 1, 0, false) && hit("!file:abc", "abc", 0, 0, true));
}

#[test]
fn wildcards_match_the_whole_name() {
    assert!(hit("*.jpg", "A.JPG", 1, 0, false) && !hit("*.jpg", "a.jpg.txt", 1, 0, false));
    assert!(hit("anh?.png", "Ảnh1.png", 1, 0, false) && !hit("anh?.png", "Ảnh12.png", 1, 0, false));
}

#[test]
fn extensions() {
    assert!(hit("ext:docx;pdf", "a.PDF", 1, 0, false) && !hit("ext:pdf", "a.pdf", 0, 0, true));
    assert!(!hit("ext:pdf", "a.pdfx", 1, 0, false) && !hit("ext:pdf", "pdf", 1, 0, false));
    assert!(!hit("ext:gitignore", ".gitignore", 1, 0, false));
}

#[test]
fn sizes() {
    assert!(hit("size:>10mb", "a", 10_485_761, 0, false) && !hit("size:>10mb", "a", 10_485_760, 0, false));
    assert!(hit("size:>=10mb", "a", 10_485_760, 0, false) && hit("size:<=1kb", "a", 1_024, 0, false));
    assert!(hit("size:1mb..5mb", "a", 1_048_576, 0, false) && hit("size:1mb..5mb", "a", 5_242_880, 0, false));
    assert!(!hit("size:1mb..5mb", "a", 5_242_881, 0, false));
    assert!(hit("size:>1.5kb", "a", 1_537, 0, false) && !hit("size:<0", "a", 0, 0, false));
    // Folders never match, even when negated.
    assert!(!hit("size:<1mb", "a", 0, 0, true) && !hit("!size:<1mb", "a", 0, 0, true));
}

#[test]
fn ages_and_kinds() {
    assert!(hit("dm:7days", "a", 1, 6, false) && !hit("dm:7days", "a", 1, 8, false));
    assert!(hit("dm:<2weeks", "a", 1, 13, false) && !hit("dm:<2weeks", "a", 1, 15, false));
    assert!(hit("dm:>1year", "a", 1, 366, false) && !hit("dm:>1year", "a", 1, 364, false));
    assert!(hit("file:", "a", 1, 0, false) && !hit("file:", "a", 0, 0, true));
    assert!(hit("folder:abc", "abc", 0, 0, true) && !hit("folder:abc", "abc", 1, 0, false));
}

#[test]
fn unfinished_conditions_are_ignored() {
    for text in ["", " ", "|", "!", "size:", "size:>", "size:1mb..", "dm:", "dm:>", "dm:tod", "dm:7", "dm:2026-", "dm:>2026-0", "dm:2026-12-0",
        "dm:2026-01-01.", "ext:", "\""] {
        assert!(parse(text).is_empty(), "{text}");
    }
    assert!(hit("ke size:>", "ke.txt", 1, 0, false) && !hit("ke size:>", "a.txt", 1, 0, false));
}

#[test]
fn wrong_conditions_are_reported() {
    let bad = [
        "dm:2026-00", "dm:2026-0-1", "dm:abc.", "size:abc", "size:5mb", "size:>5parsec", "size:>-1", "dm:2026-13", "dm:2026-02-30", "dm:abc", "dm:30days..7days",
        "abc:1", "a<b", "ke size:abc",
    ];
    for text in bad {
        let error = Query::parse(text, NOW).err().unwrap_or_else(|| panic!("{text}"));
        assert_eq!(error.code, ErrorCode::Invalid, "{text}");
    }
    assert_eq!(
        Query::parse("ke Size:abc", NOW).err().unwrap().message,
        "Không hiểu điều kiện \"Size:abc\". Ví dụ: ke hoach ext:docx size:>1mb dm:7days"
    );
}

#[test]
fn matches_paths() {
    assert!(hit_path(r"docs\ke", r"Docs\Kế hoạch.txt") && !hit_path(r"docs\ke", r"anh\ke.txt"));
    assert!(hit_path("docs/ke", r"Docs\Kế hoạch.txt"));
    assert!(hit_path(r"docs\", r"a\docs\b\c.txt") && !hit_path(r"docs\", r"a\docs"));
    assert!(hit_path(r"docs\*.pdf", r"docs\a.pdf") && hit_path(r"docs\*.pdf", r"x\docs\a.pdf"));
    assert!(!hit_path(r"docs\*.pdf", r"mydocs\a.pdf") && !hit_path(r"docs\*.pdf", r"docs\a.txt"));
}

#[test]
fn narrowing_is_safe() {
    let queries = [
        "k", "ke", "keo", "\"ke h\"", "ke ext:pdf", "ke hoach", "keo hoach", "!ke", "!keo", "ke !hoach", "ke|bao", "ke|bao|cao",
        "keo|bao", "*.pdf", "ke*.pdf", "ke*", "size:>10", "size:>100", "ke size:>10", "file:", "file:ke", "file:keo", r"docs\ke",
        r"docs\keo", "ext:pdf",
    ];
    let words = ["ke", "keo", "hoach", "bao", "cao", "x"];
    let items: Vec<(String, u64, bool)> = (0..200usize)
        .map(|i| {
            let ext = [".pdf", ".txt", ""][i % 3];
            let name = format!("{} {}{ext}", words[i % 6], words[(i / 6) % 6]);
            (name, (i * 7 % 150) as u64, i % 11 == 0)
        })
        .collect();
    let found = |q: &Query| -> Vec<bool> {
        let test = |(name, size, folder): &(String, u64, bool)| {
            let path = || format!(r"docs\{name}");
            q.matches(&Item { name, path: &path, size: *size, modified_ms: NOW, folder: *folder })
        };
        items.iter().map(test).collect()
    };
    for old in queries {
        for new in queries {
            let (a, b) = (parse(old), parse(new));
            if b.narrows(&a) {
                let lost = found(&a).iter().zip(found(&b)).any(|(&before, after)| after && !before);
                assert!(!lost, "{old} -> {new}");
            }
        }
    }
    let narrows = |old: &str, new: &str| parse(new).narrows(&parse(old));
    assert!(narrows("ke", "\"ke h\"") && narrows("ke", "keo") && narrows("ke", "ke ext:pdf") && narrows("ke", "ke hoach"));
    assert!(!narrows("!ke", "!keo") && !narrows("keo", "ke") && !narrows("ke|bao", "ke|bao|cao"));
}
