use sfe_core::update::newer;

fn ask(version: &str) -> Result<Option<String>, &'static str> {
    newer(format!(r#"{{"version":"{version}","them":1}}"#).as_bytes(), "0.9.1")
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
