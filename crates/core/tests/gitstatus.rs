use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::json;
use sfe_core::gitstatus::{GitStatus, State, parse, status};
use tempfile::tempdir;

fn git_co_san() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
}

fn chay_git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "core.hooksPath=NUL"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "lệnh git {args:?} thất bại: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn phan_tich_ten_nhanh_tu_tieu_de() {
    assert_eq!(parse(b"", "").branch, "");
    assert_eq!(parse(b"## main\0", "").branch, "main");
    assert_eq!(parse(b"## main...origin/main\0", "").branch, "main");
    assert_eq!(parse(b"## main...origin/main [ahead 1]\0", "").branch, "main");
    assert_eq!(parse(b"## feat/git-ui...origin/feat/git-ui [ahead 2, behind 3]\0", "").branch, "feat/git-ui");
    assert_eq!(parse(b"## old-branch...origin/old-branch [gone]\0", "").branch, "old-branch");
    assert_eq!(parse(b"## No commits yet on main\0", "").branch, "main");
    assert_eq!(parse(b"## No commits yet on dev/khoi-tao\0", "").branch, "dev/khoi-tao");
    assert_eq!(parse(b"## Initial commit on master\0", "").branch, "master");
    assert_eq!(parse(b"## HEAD (no branch)\0", "").branch, "HEAD");
}

#[test]
fn phan_tich_cac_trang_thai_muc_con_truc_tiep_va_viet_thuong_ten() {
    let raw = concat!(
        "## main...origin/main [ahead 1]\0",
        " M README.md\0",
        "M  Cargo.toml\0",
        "MM Lib.rs\0",
        "A  NewFile.rs\0",
        "?? Untracked.TXT\0",
        " D Removed.txt\0",
        "D  StagedDel.txt\0",
        "R  Renamed.rs\0Original.rs\0",
        "UU Conflict.rs\0",
        "!! Ignored.log\0",
        "?? Báo Cáo.PDF\0",
    );

    let got = parse(raw.as_bytes(), "");
    assert_eq!(got.branch, "main");
    assert_eq!(
        got.entries,
        BTreeMap::from([
            ("báo cáo.pdf".into(), State::Untracked),
            ("cargo.toml".into(), State::Modified),
            ("conflict.rs".into(), State::Conflicted),
            ("lib.rs".into(), State::Modified),
            ("newfile.rs".into(), State::Added),
            ("readme.md".into(), State::Modified),
            ("removed.txt".into(), State::Deleted),
            ("renamed.rs".into(), State::Renamed),
            ("stageddel.txt".into(), State::Deleted),
            ("untracked.txt".into(), State::Untracked),
        ])
    );
    assert!(!got.entries.contains_key("original.rs"));
    assert!(!got.entries.contains_key("ignored.log"));
}

#[test]
fn phan_loai_du_cac_ma_xung_dot_va_to_hop_xy() {
    let raw = concat!(
        "## merge\0",
        "DD dd.txt\0",
        "AU au.txt\0",
        "UD ud.txt\0",
        "UA ua.txt\0",
        "DU du.txt\0",
        "AA aa.txt\0",
        "UU uu.txt\0",
        "T  type_staged.txt\0",
        " T type_work.txt\0",
        "AM added_then_mod.txt\0",
        "MD mod_then_del.txt\0",
        "AD added_then_del.txt\0",
        "C  copied.txt\0source.txt\0",
    );

    let got = parse(raw.as_bytes(), "");
    for ten in ["dd.txt", "au.txt", "ud.txt", "ua.txt", "du.txt", "aa.txt", "uu.txt"] {
        assert_eq!(got.entries.get(ten), Some(&State::Conflicted), "{ten}");
    }
    assert_eq!(got.entries.get("type_staged.txt"), Some(&State::Modified));
    assert_eq!(got.entries.get("type_work.txt"), Some(&State::Modified));
    assert_eq!(got.entries.get("added_then_mod.txt"), Some(&State::Modified));
    assert_eq!(got.entries.get("mod_then_del.txt"), Some(&State::Deleted));
    assert_eq!(got.entries.get("added_then_del.txt"), Some(&State::Deleted));
    assert_eq!(got.entries.get("copied.txt"), Some(&State::Added));
    assert!(!got.entries.contains_key("source.txt"));
}

#[test]
fn thu_muc_chua_theo_doi_ket_thuc_bang_dau_gach_la_untracked() {
    let raw = b"## main\0?? NewDir/\0?? Parent/ChildDir/\0";

    let goc = parse(raw, "");
    assert_eq!(
        goc.entries,
        BTreeMap::from([
            ("newdir".into(), State::Untracked),
            ("parent".into(), State::Modified),
        ])
    );

    let trong_parent = parse(raw, "Parent/");
    assert_eq!(
        trong_parent.entries,
        BTreeMap::from([("childdir".into(), State::Untracked)])
    );

    // If the current folder itself is untracked, do not record it as its own child.
    let trong_newdir = parse(raw, "NewDir/");
    assert!(trong_newdir.entries.is_empty());
}

#[test]
fn thay_doi_sau_ben_trong_thu_muc_con_danh_dau_thu_muc_la_modified() {
    let raw = concat!(
        "## main\0",
        "A  Src/moi.rs\0",
        "?? Docs/nhap/ghi_chu.md\0",
        "D  Tests/cu.rs\0",
        "R  Pkg/moi.rs\0Pkg/cu.rs\0",
        " M Nested/a/b/c.txt\0",
    );

    let got = parse(raw.as_bytes(), "");
    assert_eq!(
        got.entries,
        BTreeMap::from([
            ("docs".into(), State::Modified),
            ("nested".into(), State::Modified),
            ("pkg".into(), State::Modified),
            ("src".into(), State::Modified),
            ("tests".into(), State::Modified),
        ])
    );
}

#[test]
fn gop_trang_thai_conflicted_thang_modified_thang_cac_loai_khac() {
    // Within the same subfolder, conflicted overrides modified regardless of order.
    let a = parse(b"## main\0 M src/a.rs\0UU src/b.rs\0", "");
    assert_eq!(a.entries.get("src"), Some(&State::Conflicted));
    let b = parse(b"## main\0UU src/b.rs\0 M src/a.rs\0", "");
    assert_eq!(b.entries.get("src"), Some(&State::Conflicted));

    // Multiple non-conflicting changes in the same subfolder roll up to Modified.
    let c = parse(b"## main\0?? sub/a.txt\0A  sub/b.txt\0D  sub/c.txt\0", "");
    assert_eq!(c.entries.get("sub"), Some(&State::Modified));

    // Children colliding when lowercased: Modified beats Untracked/Added/Deleted, and Conflicted
    // beats Modified.
    let d = parse(b"## main\0?? Foo.txt\0 M foo.txt\0", "");
    assert_eq!(d.entries.get("foo.txt"), Some(&State::Modified));
    let e = parse(b"## main\0 M Foo.txt\0?? foo.txt\0", "");
    assert_eq!(e.entries.get("foo.txt"), Some(&State::Modified));

    let f = parse(b"## main\0 M Foo.txt\0UU foo.txt\0", "");
    assert_eq!(f.entries.get("foo.txt"), Some(&State::Conflicted));
    let g = parse(b"## main\0UU Foo.txt\0 M foo.txt\0", "");
    assert_eq!(g.entries.get("foo.txt"), Some(&State::Conflicted));

    // Deleted file alongside a same-named folder with inner changes: Modified beats Deleted.
    let h = parse(b"## main\0D  muc\0?? muc/tep.txt\0", "");
    assert_eq!(h.entries.get("muc"), Some(&State::Modified));
    let i = parse(b"## main\0?? muc/tep.txt\0D  muc\0", "");
    assert_eq!(i.entries.get("muc"), Some(&State::Modified));
}

#[test]
fn bo_qua_thay_doi_nam_ngoai_prefix() {
    let raw = concat!(
        "## main\0",
        " M README.md\0",
        " M crates/shell/src/lib.rs\0",
        " M crates/core2/Cargo.toml\0",
        " M crates/core/Cargo.toml\0",
        "A  crates/core/src/gitstatus.rs\0",
        "?? crates/core/tests/\0",
    );

    let got = parse(raw.as_bytes(), "crates/core/");
    assert_eq!(
        got.entries,
        BTreeMap::from([
            ("cargo.toml".into(), State::Modified),
            ("src".into(), State::Modified),
            ("tests".into(), State::Untracked),
        ])
    );

    // Accept prefixes without a trailing `/` or with a trailing newline.
    assert_eq!(parse(raw.as_bytes(), "crates/core").entries, got.entries);
    assert_eq!(parse(raw.as_bytes(), "crates/core/\r\n").entries, got.entries);
}

#[test]
fn doi_ten_luon_tieu_thu_duong_dan_goc_du_trong_hay_ngoai_prefix() {
    // Original path intentionally resembles a status line to ensure it is skipped rather than
    // misparsed.
    let trong = b"## main\0R  moi.txt\0 M gia.txt\0?? sau.txt\0";
    let got = parse(trong, "");
    assert_eq!(
        got.entries,
        BTreeMap::from([
            ("moi.txt".into(), State::Renamed),
            ("sau.txt".into(), State::Untracked),
        ])
    );

    // Rename target is outside the prefix while the original path is inside: must still consume the
    // original path.
    let ngoai = b"## main\0R  khac/moi.txt\0src/cu.txt\0 M src/that.txt\0";
    let got_ngoai = parse(ngoai, "src/");
    assert_eq!(
        got_ngoai.entries,
        BTreeMap::from([("that.txt".into(), State::Modified)])
    );

    // Renamed then modified in the working tree (`RM`) must also consume the original path.
    let rm = b"## main\0RM doi_va_sua.txt\0 M bo_qua.txt\0";
    let got_rm = parse(rm, "");
    assert_eq!(
        got_rm.entries,
        BTreeMap::from([("doi_va_sua.txt".into(), State::Modified)])
    );
}

#[test]
fn duong_dan_co_khoang_trang_va_tuan_tu_hoa_json() {
    let raw = b"## main\0 M thu muc/tep tin.txt\0??  dau_cach.txt\0";
    let goc = parse(raw, "");
    assert_eq!(
        goc.entries,
        BTreeMap::from([
            (" dau_cach.txt".into(), State::Untracked),
            ("thu muc".into(), State::Modified),
        ])
    );

    let con = parse(raw, "thu muc/");
    assert_eq!(
        con.entries,
        BTreeMap::from([("tep tin.txt".into(), State::Modified)])
    );

    let mau = GitStatus {
        branch: "main".into(),
        entries: BTreeMap::from([
            ("a".into(), State::Added),
            ("c".into(), State::Conflicted),
            ("d".into(), State::Deleted),
            ("m".into(), State::Modified),
            ("r".into(), State::Renamed),
            ("u".into(), State::Untracked),
        ]),
    };
    assert_eq!(
        serde_json::to_value(&mau).unwrap(),
        json!({
            "branch": "main",
            "entries": {
                "a": "added",
                "c": "conflicted",
                "d": "deleted",
                "m": "modified",
                "r": "renamed",
                "u": "untracked"
            }
        })
    );
}

#[test]
fn trang_thai_kho_git_that_va_thu_muc_khong_phai_kho() {
    if !git_co_san() {
        return;
    }

    let d = tempdir().unwrap();
    assert!(status(d.path()).is_none());

    chay_git(d.path(), &["init"]);
    chay_git(d.path(), &["config", "user.name", "Tester"]);
    chay_git(d.path(), &["config", "user.email", "tester@example.com"]);

    // Before any commits exist, the branch is still parsed from `No commits yet on ...`.
    fs::write(d.path().join("README.md"), b"ban dau\n").unwrap();
    let chua_commit = status(d.path()).expect("phải đọc được trạng thái của kho mới khởi tạo");
    assert!(!chua_commit.branch.is_empty());
    assert_eq!(chua_commit.entries.get("readme.md"), Some(&State::Untracked));

    fs::create_dir(d.path().join("Sub")).unwrap();
    fs::write(d.path().join("Sub").join("Deep.txt"), b"goc\n").unwrap();
    chay_git(d.path(), &["add", "."]);
    chay_git(d.path(), &["commit", "--no-gpg-sign", "-m", "khoi tao"]);

    let sach = status(d.path()).expect("phải đọc được trạng thái kho sạch");
    assert!(!sach.branch.is_empty());
    assert!(sach.entries.is_empty());

    // Create all kinds of changes and place a decoy `git.exe` in the viewed folder.
    fs::write(d.path().join("README.md"), b"da sua\n").unwrap();
    fs::write(d.path().join("Added.txt"), b"them moi\n").unwrap();
    chay_git(d.path(), &["add", "Added.txt"]);
    fs::write(d.path().join("Moi.txt"), b"chua theo doi\n").unwrap();
    fs::write(d.path().join("Sub").join("Deep.txt"), b"sua trong con\n").unwrap();
    fs::write(d.path().join("git.exe"), b"khong duoc chay file nay").unwrap();

    let tai_goc = status(d.path()).expect("phải dùng git.exe trong PATH chứ không chạy git.exe trong dir");
    assert_eq!(tai_goc.branch, sach.branch);
    assert_eq!(tai_goc.entries.get("readme.md"), Some(&State::Modified));
    assert_eq!(tai_goc.entries.get("added.txt"), Some(&State::Added));
    assert_eq!(tai_goc.entries.get("moi.txt"), Some(&State::Untracked));
    assert_eq!(tai_goc.entries.get("sub"), Some(&State::Modified));
    assert_eq!(tai_goc.entries.get("git.exe"), Some(&State::Untracked));

    let tai_con = status(&d.path().join("Sub")).expect("phải đọc được trạng thái trong thư mục con");
    assert_eq!(tai_con.branch, sach.branch);
    assert_eq!(
        tai_con.entries,
        BTreeMap::from([("deep.txt".into(), State::Modified)])
    );
}
