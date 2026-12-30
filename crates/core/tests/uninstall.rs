use std::path::{Path, PathBuf};

use sfe_core::uninstall::{is_product_code, split_command};

fn split(command: &str, files: &[&str]) -> Option<(PathBuf, String)> {
    split_command(command, |path| files.iter().any(|file| Path::new(file) == path))
}

#[test]
fn programs_are_found_with_and_without_quotes() {
    let exe = r"C:\Program Files\A B\unins000.exe";
    assert_eq!(split(&format!("\"{exe}\" /x \"a b\""), &[]), Some((exe.into(), "/x \"a b\"".into())));
    assert_eq!(split(&format!("{exe} /x"), &[exe]), Some((exe.into(), "/x".into())));
    assert_eq!(split(exe, &[exe]), Some((exe.into(), String::new())));
    assert_eq!(split("rundll32.exe a.dll,Remove 1", &[]), Some(("rundll32.exe".into(), "a.dll,Remove 1".into())));
}

#[test]
fn a_program_planted_at_a_shorter_path_is_not_run() {
    let exe = r"C:\Program Files\A\go.exe";
    assert_eq!(split(&format!("{exe} /x"), &[r"C:\Program", exe]).unwrap().0, Path::new(exe));
    // Nothing exists there anymore: refuse instead of guessing.
    assert_eq!(split(&format!("{exe} /x"), &[]), None);
    assert_eq!(split("", &[]), None);
    assert_eq!(split("\"\" /x", &[]), None);
}

#[test]
fn product_codes_are_strict() {
    assert!(is_product_code("{0A1B2C3D-0000-1111-2222-0123456789aB}"));
    for bad in ["0A1B2C3D-0000-1111-2222-0123456789AB", "{0A1B2C3D-0000-1111-2222-0123456789AB} /x", "{x}", "Steam"] {
        assert!(!is_product_code(bad), "{bad}");
    }
}
