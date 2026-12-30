//! `sfe`: MCP server for AI, plus theme and extension validation tools.

mod check;
mod mcp;

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "Cách dùng:
  sfe mcp                                 máy chủ MCP qua stdio cho AI
  sfe ext check <thư mục> [--json]        kiểm tra một extension xem file
  sfe theme check <file.json> [--json]    kiểm tra một theme
  sfe schema theme|manifest               in JSON Schema";

fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let words: Vec<&str> = args.iter().filter(|a| *a != "--json").map(|a| a.to_str().unwrap_or("?")).collect();
    let path = || Path::new(args.iter().filter(|a| *a != "--json").nth(2).map_or("".as_ref(), |a| a.as_os_str()));
    match words.as_slice() {
        ["mcp"] => mcp::run(),
        ["ext", "check", _] => check::extension(path(), json),
        ["theme", "check", _] => check::theme(path(), json),
        ["schema", "theme"] => check::print(&sfe_core::theme::schema()),
        ["schema", "manifest"] => check::print(&sfe_core::extension::schema()),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
