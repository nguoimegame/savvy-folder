//! Lệnh người dùng tự đặt: tách tham số và điền đường dẫn. Không qua shell nào.

/// Tách theo khoảng trắng; đoạn trong ngoặc kép giữ nguyên khoảng trắng.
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

/// Điền `{dir}`, `{path}` (mục đầu tiên) và `{paths}` (mỗi mục một tham số, phải đứng riêng).
/// Tách trước, điền sau: tên file có dấu cách hay ngoặc không đổi được số tham số.
/// `None` khi mẫu cần một mục mà chưa chọn gì.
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
        // Một lượt từ trái sang: tên file có chữ `{path}` không bị điền tiếp.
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
