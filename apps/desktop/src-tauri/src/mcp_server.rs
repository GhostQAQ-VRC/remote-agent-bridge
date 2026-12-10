//! Local Streamable-HTTP MCP endpoint hosted by the desktop app.

use crate::dto::{McpAuditDto, McpRemoteDto, McpRuntimeDto};
use crate::runtime::Runtime;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use md_core::settings::Settings;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

/// Large enough for an 8 MiB `write_file` payload plus JSON escaping.
const MAX_MCP_BODY: usize = 16 * 1024 * 1024;

pub struct McpHandle {
    pub port: u16,
    pub cancel: CancellationToken,
}

#[derive(Clone)]
struct McpServerState {
    runtime: Runtime,
    token: String,
}

pub fn policy_from_settings(settings: &Settings, view_only: bool) -> md_mcp::ToolPolicy {
    let workspace = if settings.mcp_workspace.trim().is_empty() {
        md_mcp::default_workspace()
    } else {
        PathBuf::from(settings.mcp_workspace.trim())
    };
    let _ = std::fs::create_dir_all(&workspace);
    md_mcp::ToolPolicy {
        workspace,
        allow_read: settings.mcp_allow_read,
        allow_write: settings.mcp_allow_write && !view_only,
        allow_shell: settings.mcp_allow_shell && !view_only,
        allow_input: settings.mcp_allow_input && !view_only,
        allow_screen: settings.mcp_allow_screen,
        allow_clipboard_write: settings.mcp_allow_clipboard_write && !view_only,
    }
}

pub async fn start(runtime: Runtime, port: u16, token: String) -> anyhow::Result<McpHandle> {
    let settings = runtime.settings();
    let workspace = policy_from_settings(&settings, false).workspace;
    let _ = std::fs::create_dir_all(&workspace);
    let mut attempts = 0;
    let listener = loop {
        match TcpListener::bind(("127.0.0.1", port)).await {
            Ok(listener) => break listener,
            Err(err) if err.kind() == std::io::ErrorKind::AddrInUse && attempts < 10 => {
                attempts += 1;
                tokio::time::sleep(std::time::Duration::from_millis(120)).await;
            }
            Err(err) => return Err(err.into()),
        }
    };
    let actual_port = listener.local_addr()?.port();
    let cancel = CancellationToken::new();
    let state = McpServerState { runtime, token };
    let app = Router::new()
        .route("/mcp", post(mcp_endpoint).get(mcp_get))
        .route("/healthz", get(health))
        .layer(middleware::from_fn(cors))
        .layer(axum::extract::DefaultBodyLimit::max(MAX_MCP_BODY))
        .with_state(state);
    let shutdown = cancel.clone();
    tokio::spawn(async move {
        let served = axum::serve(listener, app)
            .with_graceful_shutdown(async move { shutdown.cancelled().await })
            .await;
        if let Err(err) = served {
            tracing::warn!(%err, "MCP server stopped");
        }
    });
    Ok(McpHandle {
        port: actual_port,
        cancel,
    })
}

fn is_allowed_origin(origin: &str) -> bool {
    origin == "http://127.0.0.1"
        || origin.starts_with("http://127.0.0.1:")
        || origin == "http://localhost"
        || origin.starts_with("http://localhost:")
        || origin == "http://tauri.localhost"
        || origin == "https://tauri.localhost"
        || origin == "tauri://localhost"
}

async fn cors(request: Request, next: Next) -> Response {
    let origin = request
        .headers()
        .get("origin")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    if request.method() == axum::http::Method::OPTIONS {
        return match origin.as_deref() {
            Some(origin) if is_allowed_origin(origin) => {
                with_cors_headers(Some(origin), StatusCode::NO_CONTENT.into_response())
            }
            _ => StatusCode::FORBIDDEN.into_response(),
        };
    }
    let response = next.run(request).await;
    with_cors_headers(origin.as_deref(), response)
}

fn with_cors_headers(origin: Option<&str>, mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert("vary", axum::http::HeaderValue::from_static("origin"));
    // The MCP endpoint is loopback-only and browser clients are not expected;
    // echo only loopback/WebView origins instead of `*`.
    if let Some(origin) = origin.filter(|origin| is_allowed_origin(origin)) {
        if let Ok(value) = axum::http::HeaderValue::from_str(origin) {
            headers.insert("access-control-allow-origin", value);
        }
    }
    headers.insert(
        "access-control-allow-methods",
        axum::http::HeaderValue::from_static("POST, GET, OPTIONS"),
    );
    headers.insert(
        "access-control-allow-headers",
        axum::http::HeaderValue::from_static(
            "content-type, authorization, x-api-key, x-meshdesk-token, mcp-session-id, mcp-protocol-version",
        ),
    );
    headers.insert(
        "access-control-expose-headers",
        axum::http::HeaderValue::from_static("mcp-session-id"),
    );
    response
}

async fn health(State(state): State<McpServerState>) -> Response {
    Json(json!({
        "ok": true,
        "name": "meshdesk",
        "tools": md_mcp::tool_specs().len(),
        "running": state.runtime.mcp_running(),
    }))
    .into_response()
}

async fn mcp_get() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        Json(json!({
            "error": "MeshDesk MCP uses Streamable HTTP POST. Configure the client with the /mcp URL."
        })),
    )
        .into_response()
}

async fn mcp_endpoint(State(state): State<McpServerState>, request: Request) -> Response {
    // Authenticate before buffering the body: an unauthenticated caller must
    // not be able to make the server allocate up to 16 MiB.
    let headers = request.headers().clone();
    let uri = request.uri().clone();
    if !authorized(&headers, &uri, &state.token) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": {"code": -32001, "message": "invalid or missing MeshDesk MCP token"}
            })),
        )
            .into_response();
    }
    let body = match axum::body::to_bytes(request.into_body(), MAX_MCP_BODY).await {
        Ok(body) => body,
        Err(err) => {
            return (
                StatusCode::PAYLOAD_TOO_LARGE,
                Json(md_mcp::rpc_error(
                    Value::Null,
                    -32600,
                    format!("request body rejected: {err}"),
                )),
            )
                .into_response()
        }
    };
    let parsed: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(md_mcp::rpc_error(
                    Value::Null,
                    -32700,
                    format!("parse error: {err}"),
                )),
            )
                .into_response()
        }
    };
    if let Value::Array(items) = parsed {
        let mut responses = Vec::new();
        for item in items {
            if let Some(response) = handle_one(item, &state).await {
                responses.push(response);
            }
        }
        if responses.is_empty() {
            return StatusCode::ACCEPTED.into_response();
        }
        return Json(Value::Array(responses)).into_response();
    }
    match handle_one(parsed, &state).await {
        Some(response) => Json(response).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

fn authorized(headers: &HeaderMap, uri: &Uri, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::trim)
            .unwrap_or("")
    };
    let bearer = header("authorization");
    let bearer = bearer
        .strip_prefix("Bearer ")
        .or_else(|| bearer.strip_prefix("bearer "))
        .unwrap_or("");
    if bearer == token || header("x-api-key") == token || header("x-meshdesk-token") == token {
        return true;
    }
    uri.query()
        .map(|query| {
            query.split('&').any(|pair| {
                let mut parts = pair.splitn(2, '=');
                parts.next() == Some("token") && parts.next() == Some(token)
            })
        })
        .unwrap_or(false)
}

async fn handle_one(request: Value, state: &McpServerState) -> Option<Value> {
    let id = request.get("id").cloned();
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let is_notification = id.is_none();
    let id_value = id.clone().unwrap_or(Value::Null);

    let result: Result<Value, (i64, String)> = match method {
        "initialize" => Ok(md_mcp::initialize_result(&params)),
        "notifications/initialized" | "notifications/cancelled" => return None,
        "ping" => Ok(json!({})),
        "tools/list" => Ok(md_mcp::tools_list_result()),
        "tools/call" => tool_call(params, state).await,
        "resources/list" => Ok(json!({"resources": []})),
        "resources/templates/list" => Ok(json!({"resourceTemplates": []})),
        "prompts/list" => Ok(json!({"prompts": []})),
        _ => Err((-32601, format!("method not found: {method}"))),
    };
    if is_notification {
        return None;
    }
    Some(match result {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id_value, "result": result}),
        Err((code, message)) => md_mcp::rpc_error(id_value, code, message),
    })
}

async fn tool_call(params: Value, state: &McpServerState) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, "tools/call requires a tool name".to_string()))?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let target = args
        .get("target")
        .and_then(Value::as_str)
        .unwrap_or("local")
        .to_string();
    if target != "local" && target != "remote" {
        return Ok(md_mcp::tool_call_result(&md_mcp::ToolOutcome::error(
            "target must be \"local\" or \"remote\"",
        )));
    }
    let started = std::time::Instant::now();
    let outcome = if target == "remote" {
        match state.runtime.mcp_remote_call(name, args).await {
            Ok(value) => value,
            Err(message) => md_mcp::tool_call_result(&md_mcp::ToolOutcome::error(message)),
        }
    } else {
        let settings = state.runtime.settings();
        let policy = policy_from_settings(&settings, false);
        let ctx = md_mcp::ToolContext::new(policy, local_app_info(&state.runtime));
        let outcome = md_mcp::execute(name, &args, &ctx).await;
        md_mcp::tool_call_result(&outcome)
    };
    let ok = !outcome
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let summary = audit_summary(&outcome);
    state.runtime.push_mcp_audit(McpAuditDto {
        id: uuid::Uuid::new_v4().to_string(),
        at: md_core::util::now_ms(),
        tool: name.to_string(),
        target: target.clone(),
        ok,
        duration_ms: started.elapsed().as_millis() as u64,
        summary,
    });
    Ok(outcome)
}

pub(crate) fn audit_summary(outcome: &Value) -> String {
    let text = outcome
        .get("content")
        .and_then(Value::as_array)
        .and_then(|items| {
            items.iter().find_map(|item| {
                if item.get("type").and_then(Value::as_str) == Some("text") {
                    item.get("text").and_then(Value::as_str)
                } else {
                    None
                }
            })
        })
        .unwrap_or("");
    if let Ok(value) = serde_json::from_str::<Value>(text) {
        if let Some(path) = value.get("path").and_then(Value::as_str) {
            let bytes = value
                .get("bytesWritten")
                .or_else(|| value.get("bytes"))
                .and_then(Value::as_u64)
                .unwrap_or(0);
            return format!("{path} · {bytes} B");
        }
        if let Some(code) = value.get("exitCode").and_then(Value::as_i64) {
            let stdout = value
                .get("stdout")
                .and_then(Value::as_str)
                .unwrap_or("")
                .lines()
                .next()
                .unwrap_or("");
            return format!("退出码 {code} · {}", truncate_text(stdout, 90));
        }
        if let Some(displays) = value.get("displays").and_then(Value::as_array) {
            return format!("系统信息 · {} 个显示器", displays.len());
        }
        if let Some(entries) = value.get("entries").and_then(Value::as_array) {
            return format!("列出 {} 项", entries.len());
        }
    }
    text.lines()
        .next()
        .unwrap_or("")
        .chars()
        .take(160)
        .collect()
}

fn truncate_text(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(max).collect::<String>())
    }
}

fn local_app_info(runtime: &Runtime) -> Value {
    let controller = runtime.inner.controller_session.lock().clone();
    let host = runtime.inner.host_session.lock().clone();
    let mut session = Value::Null;
    if let Some(current) = controller.or(host) {
        session = json!({
            "id": current.id,
            "direction": current.direction,
            "phase": current.phase,
            "peer": {
                "code": current.peer.code,
                "name": current.peer.name,
                "platform": current.peer.platform,
            },
            "route": current.route.map(|route| json!({
                "kind": route.kind,
                "label": route.label,
                "rttMs": route.rtt_ms,
            })),
            "viewOnly": current.view_only,
            "controlAllowed": current.control_allowed,
        });
    }
    json!({
        "role": "desktop",
        "mcp": {
            "server": "meshdesk",
            "transport": "streamable-http",
            "targets": ["local", "remote"],
        },
        "session": session,
    })
}

pub fn runtime_state(runtime: &Runtime) -> McpRuntimeDto {
    let settings = runtime.settings();
    let running = runtime.mcp_running();
    let port = runtime.mcp_port();
    let token = settings.mcp_token.clone();
    let workspace = policy_from_settings(&settings, false).workspace;
    let remote = runtime
        .inner
        .controller_session
        .lock()
        .as_ref()
        .map(|session| McpRemoteDto {
            code: session.peer.code.clone(),
            name: session.peer.name.clone(),
            view_only: session.view_only,
            control_allowed: session.control_allowed,
            route: session
                .route
                .as_ref()
                .map(|route| route.label.clone())
                .unwrap_or_default(),
        });
    let bridge_path = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("md-mcp.exe")))
        .filter(|path| path.exists())
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "md-mcp.exe".to_string());
    McpRuntimeDto {
        running,
        port,
        url: format!("http://127.0.0.1:{port}/mcp"),
        token,
        bridge_path,
        tools: md_mcp::tool_specs(),
        audit: runtime.mcp_audit(),
        remote,
        error: runtime.mcp_error(),
        workspace: workspace.display().to_string(),
    }
}
