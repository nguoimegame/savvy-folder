mod common;

use std::fs;
use std::path::PathBuf;

use common::{ai, junction};
use sfe_core::access::Caller;
use sfe_core::error::ErrorCode;
use sfe_core::settings::AiSettings;
use tempfile::{TempDir, tempdir};

/// `docs` is allowed; `docs2` shares the prefix but is not allowed.
fn tree() -> (TempDir, PathBuf, PathBuf) {
    let d = tempdir().unwrap();
    let base = d.path().canonicalize().unwrap();
    let base = PathBuf::from(base.to_str().unwrap().trim_start_matches(r"\\?\"));
    let (docs, docs2) = (base.join("docs"), base.join("docs2"));
    fs::create_dir_all(docs.join("Con")).ok();
    fs::create_dir_all(docs.join("sub")).unwrap();
    fs::create_dir_all(&docs2).unwrap();
    fs::write(docs.join("sub/a.txt"), "a").unwrap();
    fs::write(docs2.join("secret.txt"), "s").unwrap();
    (d, docs, docs2)
}

#[test]
fn ai_is_off_by_default() {
    let (_d, docs, _) = tree();
    let off = Caller::Ai(AiSettings { enabled: false, roots: vec![docs.clone()] });
    assert_eq!(off.check(&docs).unwrap_err().code, ErrorCode::Disabled);
    assert_eq!(Caller::Ai(AiSettings::default()).check(&docs).unwrap_err().code, ErrorCode::Disabled);
}

#[test]
fn ai_reads_inside_roots_with_any_letter_case() {
    let (_d, docs, _) = tree();
    let caller = ai(&[&docs]);
    let real = caller.check(&docs.join("sub/a.txt")).unwrap();
    assert_eq!(real, docs.join("sub").join("a.txt"));
    assert!(caller.check(&PathBuf::from(docs.to_str().unwrap().to_uppercase())).is_ok());
}

#[test]
fn ai_cannot_leave_roots() {
    let (_d, docs, docs2) = tree();
    junction(&docs.join("out"), &docs2);
    let caller = ai(&[&docs]);
    let dotdot = docs.join("sub").join("..").join("..").join("docs2").join("secret.txt");
    let junction_out = docs.join("out").join("secret.txt");
    let missing_behind_junction = docs.join("out").join("nothing.txt");
    let sibling = docs2.join("secret.txt");
    let stream = PathBuf::from(format!("{}:ads", docs.join("sub/a.txt").display()));
    let verbatim = PathBuf::from(format!(r"\\?\{}", sibling.display()));
    let relative = PathBuf::from(r"sub\a.txt");
    for path in [dotdot, junction_out, missing_behind_junction, sibling, stream, verbatim, relative] {
        assert_eq!(caller.check(&path).unwrap_err().code, ErrorCode::OutsideScope, "{path:?}");
    }
}

#[test]
fn network_paths_are_refused_without_touching_them() {
    let (_d, docs, _) = tree();
    let caller = ai(&[&docs]);
    let started = std::time::Instant::now();
    // Nonexistent host: hitting the network would take several seconds and return NotFound.
    for path in [r"\\sfe-khong-ton-tai\share\x", r"\\.\PhysicalDrive0", r"\\?\UNC\sfe-khong-ton-tai\share"] {
        assert_eq!(caller.check(path.as_ref()).unwrap_err().code, ErrorCode::OutsideScope, "{path}");
    }
    assert!(started.elapsed().as_millis() < 500);
}

#[test]
fn missing_file_inside_roots_is_not_found() {
    let (_d, docs, _) = tree();
    assert_eq!(ai(&[&docs]).check(&docs.join("không có.txt")).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn user_is_not_limited_to_roots() {
    let (_d, _, docs2) = tree();
    assert!(Caller::User.check(&docs2.join("secret.txt")).is_ok());
}
