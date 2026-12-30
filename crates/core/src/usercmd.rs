//! Custom user commands: split arguments and substitute paths without invoking a shell.

/// Split on whitespace; double-quoted spans preserve whitespace.
fn split(args: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted, mut open) = (Vec::new(), String::new(), false, false);
    for c in args.chars() {
        match c {
            '"' => (quoted, open) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if open {
                    out.push(std::mem::take(&mut word));
                    open = false;
                }
            }
            c => {
                word.push(c);
                open = true;
            }
        }
    }
    if open {
        out.push(word);
    }
    out
}

/// Substitute `{dir}`, `{path}` (first item), and `{paths}` (one argument per item; must stand
/// alone). Splits first, then substitutes: spaces or quotes in file names cannot alter the
/// argument count. Returns `None` if the template requires an item when nothing is selected.
pub fn arguments(template: &str, dir: &str, paths: &[String]) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for word in split(template) {
        if word == "{paths}" {
            if paths.is_empty() {
                return None;
            }
            out.extend(paths.iter().cloned());
            continue;
        }
        let mut rest = word.as_str();
        let mut filled = String::new();
        // Single left-to-right pass: a file name containing `{path}` is not substituted again.
        while let Some(at) = rest.find('{') {
            filled.push_str(&rest[..at]);
            rest = &rest[at..];
            if let Some(after) = rest.strip_prefix("{dir}") {
                filled.push_str(dir);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("{path}") {
                filled.push_str(paths.first()?);
                rest = after;
            } else {
                filled.push('{');
                rest = &rest[1..];
            }
        }
        filled.push_str(rest);
        out.push(filled);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::arguments;

    #[test]
    fn placeholders_stay_one_argument_each() {
        let paths = ["C:\\a b\\x & y.txt".to_string(), "C:\\{dir}.txt".to_string()];
        let got = arguments(r#"-n "{path}" {paths} --in={dir} "" {khac}"#, "C:\\a b", &paths).unwrap();
        assert_eq!(got, ["-n", &paths[0], &paths[0], &paths[1], "--in=C:\\a b", "", "{khac}"]);
    }

    #[test]
    fn a_template_that_needs_a_selection_is_refused_without_one() {
        assert_eq!(arguments("{path}", "d", &[]), None);
        assert_eq!(arguments("{paths}", "d", &[]), None);
        assert_eq!(arguments("", "d", &[]), Some(Vec::new()));
    }
}
