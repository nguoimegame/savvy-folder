use std::fs;
use std::path::Path;

use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{RoleClient, RunningService};
use rmcp::transport::TokioChildProcess;
use serde_json::{Value, json};
use tempfile::tempdir;
use tokio::process::Command;

type Client = RunningService<RoleClient, ()>;

/// Run the real `sfe mcp` binary with an isolated data directory for testing.
async fn start(data: &Path) -> Client {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sfe"));
    command.arg("mcp").env("SFE_DATA_DIR", data);
    ().serve(TokioChildProcess::new(command).unwrap()).await.expect("không nối được")
}

fn allow(data: &Path, root: &Path) {
    let settings = json!({ "ai": { "enabled": true, "roots": [root] } });
    fs::write(data.join("settings.json"), settings.to_string()).unwrap();
}

async fn call(client: &Client, name: &'static str, args: Value) -> (bool, String) {
    let mut params = CallToolRequestParams::new(name);
    params.arguments = args.as_object().cloned();
    let result: CallToolResult = client.call_tool(params).await.expect("lỗi giao thức");
    let text = result.content.iter().filter_map(|c| c.as_text()).map(|t| t.text.clone()).collect();
    (result.is_error == Some(true), text)
}

#[tokio::test]
async fn tools_match_registry() {
    let data = tempdir().unwrap();
    let client = start(data.path()).await;
    let tools = client.list_all_tools().await.unwrap();
    let mut names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
    names.sort();
    assert_eq!(names, ["file_info", "find_by_name", "list_folder", "list_roots", "read_text"]);
    for tool in &tools {
        assert_eq!(tool.input_schema.get("type"), Some(&json!("object")), "{}", tool.name);
        assert_eq!(tool.annotations.as_ref().and_then(|a| a.read_only_hint), Some(true), "{}", tool.name);
    }
}

#[tokio::test]
async fn disabled_by_default_explains_how_to_enable() {
    let data = tempdir().unwrap();
    let client = start(data.path()).await;
    let (is_error, text) = call(&client, "list_roots", json!({})).await;
    assert!(is_error);
    assert!(text.contains("Cài đặt") && text.contains("disabled"), "{text}");
}

#[tokio::test]
async fn turning_off_takes_effect_without_restart() {
    let data = tempdir().unwrap();
    let files = tempdir().unwrap();
    fs::write(files.path().join("a.txt"), "xin chào").unwrap();
    allow(data.path(), files.path());
    let client = start(data.path()).await;
    let input = json!({ "path": files.path().join("a.txt") });
    let (is_error, text) = call(&client, "read_text", input.clone()).await;
    assert!(!is_error && text.contains("xin chào"), "{text}");
    fs::write(data.path().join("settings.json"), r#"{"ai":{"enabled":false,"roots":[]}}"#).unwrap();
    assert!(call(&client, "read_text", input).await.0);
}

#[tokio::test]
async fn bad_arguments_keep_connection_alive() {
    let data = tempdir().unwrap();
    allow(data.path(), data.path());
    let client = start(data.path()).await;
    let (is_error, text) = call(&client, "list_folder", json!({ "pth": 1 })).await;
    assert!(is_error && text.contains("invalid"), "{text}");
    assert!(call(&client, "format_disk", json!({})).await.0);
    assert!(!call(&client, "list_roots", json!({})).await.0);
}
