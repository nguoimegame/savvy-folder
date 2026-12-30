//! MCP over stdio. Tools come from the action catalog; permissions are re-read on every call.
//! stdout is reserved for the protocol; all logs go to stderr.

use std::process::ExitCode;
use std::sync::Arc;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, ListToolsResult, PaginatedRequestParams,
    ServerCapabilities, ServerConfig, Tool, ToolAnnotations,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, ServerHandler, ServiceExt};
use serde_json::{Value, json};
use sfe_core::access::Caller;
use sfe_core::action::{Registry, Risk};
use sfe_core::error::{ErrorCode, SfeError};
use sfe_core::settings::{data_dir, read_settings};

#[derive(Clone)]
struct Server {
    registry: Arc<Registry>,
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("savvyfolder", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Read-only access to folders the user chose in SavvyFolder. Call list_roots first. \
                 Error messages are in Vietnamese; the `code` field tells you what happened.",
            )
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let tools = self
            .registry
            .specs()
            .into_iter()
            .filter(|spec| spec.risk == Risk::Read)
            .map(|spec| {
                let schema = spec.input_schema.as_object().cloned().unwrap_or_default();
                Tool::new(spec.id, spec.description, Arc::new(schema))
                    .with_annotations(ToolAnnotations::new().read_only(true))
            })
            .collect();
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let registry = self.registry.clone();
        // Perform disk reads off the async thread so the protocol stays responsive.
        let outcome = tokio::task::spawn_blocking(move || {
            // Re-read on every call so disabling access in the app takes effect immediately. Read-only:
            // corrupt or unreadable settings are treated as disabled.
            let caller = Caller::Ai(read_settings(&data_dir()).map(|s| s.ai).unwrap_or_default());
            let input = request.arguments.map_or(Value::Null, Value::Object);
            registry.run(&request.name, &caller, input)
        })
        .await
        .unwrap_or_else(|e| Err(SfeError::new(ErrorCode::Io, e.to_string())));
        Ok(match outcome {
            Ok(value) => CallToolResult::structured(value),
            Err(error) => CallToolResult::structured_error(json!(error)),
        }
        .into())
    }
}

pub fn run() -> ExitCode {
    let served = tokio::runtime::Builder::new_current_thread().enable_time().build().map_err(|e| e.to_string()).and_then(|runtime| {
        runtime.block_on(async {
            let server = Server { registry: Arc::new(Registry::standard()) };
            let running = server.serve(rmcp::transport::stdio()).await.map_err(|e| e.to_string())?;
            running.waiting().await.map_err(|e| e.to_string())
        })
    });
    match served {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("sfe mcp: {error}");
            ExitCode::FAILURE
        }
    }
}
