use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};
use sfe_core::extension::{builtin_dir, check_install};
use sfe_core::theme::{Issue, check_user_theme};

pub fn print(value: &Value) -> ExitCode {
    println!("{}", serde_json::to_string_pretty(value).unwrap_or_default());
    ExitCode::SUCCESS
}

/// Exit code 0 when valid, 1 on error.
fn report(result: Result<(), Vec<Issue>>, as_json: bool) -> ExitCode {
    let issues = result.err().unwrap_or_default();
    if as_json {
        let _ = print(&json!({ "ok": issues.is_empty(), "issues": issues }));
    } else if issues.is_empty() {
        println!("Hợp lệ.");
    } else {
        for issue in &issues {
            println!("{}: {}", issue.path, issue.message);
        }
    }
    ExitCode::from(u8::from(!issues.is_empty()))
}

pub fn extension(dir: &Path, as_json: bool) -> ExitCode {
    // `.` has no folder name to compare against `id`, so resolve it to a full path first.
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let builtin = builtin_dir(&std::env::current_exe().unwrap_or_default());
    report(check_install(&dir, &builtin).map(drop), as_json)
}

pub fn theme(file: &Path, as_json: bool) -> ExitCode {
    let result = std::fs::read_to_string(file)
        .map_err(|e| vec![Issue { path: file.display().to_string(), message: format!("Không đọc được file: {e}") }])
        .and_then(|json| check_user_theme(&json).map(drop));
    report(result, as_json)
}
