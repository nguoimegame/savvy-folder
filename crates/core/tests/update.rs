use sfe_core::update::{Release, newer};

const SHA: &str = "4f0e1dff4924c3a796201e8334655982c82914be416ea84c0c27d7f508eff8e6";

fn ask(version: &str) -> Result<Option<String>, &'static str> {
    newer(format!(r#"{{"version":"{version}","them":1}}"#).as_bytes(), "0.9.1").map(|found| found.map(|r| r.version))
}

#[test]
fn only_a_higher_version_is_reported() {
    // Compare numerically, not lexicographically: 0.10.0 is newer than 0.9.1.
    assert_eq!(ask("0.10.0"), Ok(Some("0.10.0".into())));
    assert_eq!(ask("0.9.2"), Ok(Some("0.9.2".into())));
    assert_eq!(ask("0.9.1"), Ok(None));
    assert_eq!(ask("0.8.9"), Ok(None));
}

#[test]
fn anything_but_three_numbers_is_refused() {
    for odd in ["", "1", "1.2", "1.2.3.4", "1.2.x", "1..2", "+1.2.3", "9.9.9 <b>", "99999999999.0.0"] {
        assert!(ask(odd).is_err(), "{odd}");
    }
    for json in ["", "[]", "{}", "<html>", r#"{"version":1}"#] {
        assert!(newer(json.as_bytes(), "0.9.1").is_err(), "{json}");
    }
}

#[test]
fn the_hash_is_optional_but_must_be_whole() {
    let sha = |json: &str| newer(json.as_bytes(), "0.9.1").unwrap().unwrap().sha256;
    assert_eq!(sha(r#"{"version":"1.0.0"}"#), None);
    assert_eq!(sha(&format!(r#"{{"version":"1.0.0","sha256":"{}"}}"#, SHA.to_uppercase())).as_deref(), Some(SHA));
    for odd in ["", "abc", &SHA[1..], &format!("{SHA}0"), &SHA.replace('4', "g")] {
        assert_eq!(sha(&format!(r#"{{"version":"1.0.0","sha256":"{odd}"}}"#)), None, "{odd}");
    }
}

#[test]
fn the_download_address_depends_only_on_the_version() {
    let release = Release { version: "1.2.3".into(), sha256: None };
    assert_eq!(release.url(), "https://github.com/nguoimegame/savvy-folder/releases/download/savvyfolder-1.2.3/SavvyFolder-1.2.3-setup.exe");
}
