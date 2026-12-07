//! MCP tool surface for MeshDesk.
//!
//! The same executor runs on the local machine (MCP HTTP server) and on the remote
//! host (relayed over the encrypted MD/1 session), so an agent sees one tool set no
//! matter which side of the connection it is operating.

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const SERVER_NAME: &str = "meshdesk";
pub const SERVER_TITLE: &str = "MeshDesk Remote Control";
pub const SUPPORTED_PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
pub const LATEST_PROTOCOL_VERSION: &str = "2025-06-18";

const MAX_READ_BYTES: usize = 2 * 1024 * 1024;
const MAX_WRITE_BYTES: usize = 8 * 1024 * 1024;
const MAX_OUTPUT_BYTES: usize = 128 * 1024;
const MAX_COMMAND_LEN: usize = 16 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolPolicy {
    pub workspace: PathBuf,
    pub allow_read: bool,
    pub allow_write: bool,
    pub allow_shell: bool,
    pub allow_input: bool,
    pub allow_screen: bool,
    pub allow_clipboard_write: bool,
}

impl Default for ToolPolicy {
    fn default() -> Self {
        Self {
            workspace: default_workspace(),
            allow_read: true,
            allow_write: false,
            allow_shell: false,
            allow_input: false,
            allow_screen: true,
            allow_clipboard_write: false,
        }
    }
}

impl ToolPolicy {
    pub fn read_only(workspace: impl Into<PathBuf>) -> Self {
        Self {
            workspace: workspace.into(),
            ..Self::default()
        }
    }
}

pub fn default_workspace() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolContext {
    pub policy: ToolPolicy,
    #[serde(default)]
    pub app: Value,
}

impl ToolContext {
    pub fn new(policy: ToolPolicy, app: Value) -> Self {
        Self { policy, app }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolOutcome {
    pub content: Vec<ToolContent>,
    #[serde(rename = "isError")]
    pub is_error: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ToolContent {
    Text {
        text: String,
    },
    Image {
        data: String,
        #[serde(rename = "mimeType")]
        mime_type: String,
    },
}

impl ToolOutcome {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            content: vec![ToolContent::Text { text: text.into() }],
            is_error: false,
        }
    }

    pub fn json(value: &Value) -> Self {
        Self::text(serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".into()))
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            content: vec![ToolContent::Text {
                text: message.into(),
            }],
            is_error: true,
        }
    }

    pub fn image(png: Vec<u8>, caption: impl Into<String>) -> Self {
        let encoded = base64::engine::general_purpose::STANDARD.encode(png);
        Self {
            content: vec![
                ToolContent::Image {
                    data: encoded,
                    mime_type: "image/png".into(),
                },
                ToolContent::Text {
                    text: caption.into(),
                },
            ],
            is_error: false,
        }
    }
}

/// Tool catalog published through `tools/list`.
pub fn tool_specs() -> Vec<Value> {
    vec![
        json!({
            "name": "meshdesk_get_info",
            "title": "Get system information",
            "description": "Return host, OS, displays, workspace and MeshDesk session information. Start here when you need context.",
            "inputSchema": {
                "type": "object",
                "properties": target_property(),
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false}
        }),
        json!({
            "name": "meshdesk_list_files",
            "title": "List directory",
            "description": "List files and folders inside the allowed workspace. Relative paths are resolved against the workspace.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Directory path, relative to the workspace or absolute inside it.", "default": "."},
                    "target": target_schema()
                },
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false}
        }),
        json!({
            "name": "meshdesk_read_file",
            "title": "Read file",
            "description": "Read a UTF-8 text file. Binary files are returned as base64 with an encoding marker. Paths are restricted to the workspace.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "File path inside the workspace."},
                    "maxBytes": {"type": "integer", "minimum": 1, "maximum": 4194304, "default": 262144},
                    "target": target_schema()
                },
                "required": ["path"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false}
        }),
        json!({
            "name": "meshdesk_write_file",
            "title": "Write file",
            "description": "Create or overwrite a text file, optionally appending. Requires the file-write permission on the target machine.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "File path inside the workspace."},
                    "content": {"type": "string", "description": "UTF-8 content to write."},
                    "append": {"type": "boolean", "default": false},
                    "createDirs": {"type": "boolean", "default": true},
                    "target": target_schema()
                },
                "required": ["path", "content"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "meshdesk_run_command",
            "title": "Run shell command",
            "description": "Run a command through cmd.exe on the target and return exit code, stdout and stderr. Requires the shell permission. Prefer non-interactive commands.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "command": {"type": "string", "description": "Command line, executed with cmd /C."},
                    "cwd": {"type": "string", "description": "Optional working directory inside the workspace."},
                    "timeoutMs": {"type": "integer", "minimum": 1000, "maximum": 120000, "default": 30000},
                    "target": target_schema()
                },
                "required": ["command"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "meshdesk_capture_screen",
            "title": "Capture screen",
            "description": "Capture the target desktop and return a PNG image plus dimensions. Use this to verify the result of UI actions.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "displayId": {"type": "integer", "description": "Optional display id from meshdesk_get_info."},
                    "maxWidth": {"type": "integer", "minimum": 320, "maximum": 1920, "default": 1440},
                    "target": target_schema()
                },
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false}
        }),
        json!({
            "name": "meshdesk_mouse",
            "title": "Move or click mouse",
            "description": "Move the pointer, click, double-click, right-click, middle-click or scroll on the target desktop. Coordinates are display-local pixels.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "enum": ["move", "click", "double_click", "right_click", "middle_click", "scroll"], "default": "click"},
                    "x": {"type": "integer"},
                    "y": {"type": "integer"},
                    "delta": {"type": "integer", "description": "Scroll wheel steps for action=scroll.", "default": 1},
                    "displayId": {"type": "integer"},
                    "target": target_schema()
                },
                "required": ["x", "y"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "meshdesk_type_text",
            "title": "Type text",
            "description": "Type Unicode text into the focused application on the target desktop.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": {"type": "string"},
                    "target": target_schema()
                },
                "required": ["text"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "meshdesk_hotkey",
            "title": "Press keyboard shortcut",
            "description": "Press a keyboard shortcut such as [\"ctrl\",\"c\"] or [\"alt\",\"tab\"]. Supports ctrl/alt/shift/win, letters, digits, F1-F12, arrows, enter, tab, esc, space, backspace, delete.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "keys": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 4},
                    "target": target_schema()
                },
                "required": ["keys"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "meshdesk_clipboard",
            "title": "Read or write clipboard",
            "description": "Read the target clipboard, or write text to it when clipboard-write permission is enabled.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "enum": ["get", "set"], "default": "get"},
                    "text": {"type": "string", "description": "Text for action=set."},
                    "target": target_schema()
                },
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}
        }),
        json!({
            "name": "meshdesk_list_processes",
            "title": "List processes",
            "description": "List running processes on the target (name, pid, memory). Read-only.",
            "inputSchema": {
                "type": "object",
                "properties": target_property(),
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false}
        }),
        json!({
            "name": "meshdesk_session",
            "title": "Get MeshDesk session",
            "description": "Return the current MeshDesk session, connection route and control permission as seen by this endpoint.",
            "inputSchema": {
                "type": "object",
                "properties": target_property(),
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false}
        }),
    ]
}

fn target_schema() -> Value {
    json!({
        "type": "string",
        "enum": ["local", "remote"],
        "default": "local",
        "description": "local = this machine; remote = the active outgoing MeshDesk session."
    })
}

fn target_property() -> serde_json::Map<String, Value> {
    let mut map = serde_json::Map::new();
    map.insert("target".into(), target_schema());
    map
}

/// Execute a tool against the current machine. `target=remote` is routed by the
/// caller before this function is reached.
pub async fn execute(tool: &str, args: &Value, ctx: &ToolContext) -> ToolOutcome {
    if args.get("target").and_then(Value::as_str) == Some("remote") {
        return ToolOutcome::error(
            "target=remote must be relayed through the active MeshDesk session",
        );
    }
    match tool {
        "meshdesk_get_info" | "meshdesk_session" => info(ctx),
        "meshdesk_list_files" => list_files(args, ctx),
        "meshdesk_read_file" => read_file(args, ctx),
        "meshdesk_write_file" => write_file(args, ctx),
        "meshdesk_run_command" => run_command(args, ctx).await,
        "meshdesk_capture_screen" => capture_screen(args, ctx).await,
        "meshdesk_mouse" => mouse(args, ctx).await,
        "meshdesk_type_text" => type_text(args, ctx).await,
        "meshdesk_hotkey" => hotkey(args, ctx).await,
        "meshdesk_clipboard" => clipboard(args, ctx).await,
        "meshdesk_list_processes" => list_processes(ctx).await,
        other => ToolOutcome::error(format!("unknown tool: {other}")),
    }
}

fn info(ctx: &ToolContext) -> ToolOutcome {
    let displays = md_capture::list_displays()
        .unwrap_or_default()
        .into_iter()
        .map(|display| {
            json!({
                "id": display.id,
                "name": display.name,
                "x": display.x,
                "y": display.y,
                "width": display.w,
                "height": display.h,
                "scale": display.scale,
                "primary": display.primary,
            })
        })
        .collect::<Vec<_>>();
    let mut value = match &ctx.app {
        Value::Object(_) => ctx.app.clone(),
        _ => json!({}),
    };
    if let Value::Object(map) = &mut value {
        map.insert(
            "system".into(),
            json!({
                "hostname": std::env::var("COMPUTERNAME").unwrap_or_default(),
                "username": std::env::var("USERNAME").unwrap_or_default(),
                "os": std::env::consts::OS,
                "arch": std::env::consts::ARCH,
                "cwd": std::env::current_dir().map(|p| p.display().to_string()).unwrap_or_default(),
                "workspace": ctx.policy.workspace.display().to_string(),
            }),
        );
        map.insert("displays".into(), Value::Array(displays));
        map.insert(
            "permissions".into(),
            json!({
                "read": ctx.policy.allow_read,
                "write": ctx.policy.allow_write,
                "shell": ctx.policy.allow_shell,
                "input": ctx.policy.allow_input,
                "screen": ctx.policy.allow_screen,
                "clipboardWrite": ctx.policy.allow_clipboard_write,
            }),
        );
    }
    ToolOutcome::json(&value)
}

fn list_files(args: &Value, ctx: &ToolContext) -> ToolOutcome {
    if !ctx.policy.allow_read {
        return ToolOutcome::error("file-read permission is disabled on this endpoint");
    }
    let raw = str_arg(args, "path").unwrap_or(".");
    let dir = match resolve_path(&ctx.policy, raw) {
        Ok(path) => path,
        Err(err) => return ToolOutcome::error(err.to_string()),
    };
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(err) => return ToolOutcome::error(format!("cannot list {}: {err}", dir.display())),
    };
    let mut items = Vec::new();
    for entry in entries.flatten().take(500) {
        let metadata = entry.metadata().ok();
        items.push(json!({
            "name": entry.file_name().to_string_lossy(),
            "path": pretty_path(&entry.path()),
            "dir": metadata.as_ref().map(|m| m.is_dir()).unwrap_or(false),
            "size": metadata.as_ref().map(|m| m.len()).unwrap_or(0),
            "modifiedMs": metadata.as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64),
        }));
    }
    items.sort_by(|a, b| {
        b["dir"]
            .as_bool()
            .unwrap_or(false)
            .cmp(&a["dir"].as_bool().unwrap_or(false))
            .then_with(|| {
                a["name"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .cmp(&b["name"].as_str().unwrap_or("").to_lowercase())
            })
    });
    ToolOutcome::json(&json!({
        "path": pretty_path(&dir),
        "entries": items,
        "truncated": items.len() == 500,
    }))
}

fn read_file(args: &Value, ctx: &ToolContext) -> ToolOutcome {
    if !ctx.policy.allow_read {
        return ToolOutcome::error("file-read permission is disabled on this endpoint");
    }
    let Some(raw) = str_arg(args, "path") else {
        return ToolOutcome::error("path is required");
    };
    let path = match resolve_path(&ctx.policy, raw) {
        Ok(path) => path,
        Err(err) => return ToolOutcome::error(err.to_string()),
    };
    let max = args
        .get("maxBytes")
        .and_then(Value::as_u64)
        .unwrap_or(262_144)
        .clamp(1, 4 * 1024 * 1024) as usize;
    let metadata = match std::fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(err) => {
            return ToolOutcome::error(format!("cannot read {}: {err}", pretty_path(&path)))
        }
    };
    if !metadata.is_file() {
        return ToolOutcome::error(format!("{} is not a file", pretty_path(&path)));
    }
    if metadata.len() as usize > MAX_READ_BYTES {
        return ToolOutcome::error(format!(
            "file is {} bytes; limit is {MAX_READ_BYTES}",
            metadata.len()
        ));
    }
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) => {
            return ToolOutcome::error(format!("cannot read {}: {err}", pretty_path(&path)))
        }
    };
    let slice = &bytes[..bytes.len().min(max)];
    match std::str::from_utf8(slice) {
        Ok(text) => ToolOutcome::text(format!(
            "path: {}\nbytes: {}\n\n{text}",
            pretty_path(&path),
            bytes.len()
        )),
        Err(_) => ToolOutcome::json(&json!({
            "path": pretty_path(&path),
            "bytes": bytes.len(),
            "encoding": "base64",
            "truncated": bytes.len() > slice.len(),
            "data": base64::engine::general_purpose::STANDARD.encode(slice),
        })),
    }
}

fn write_file(args: &Value, ctx: &ToolContext) -> ToolOutcome {
    if !ctx.policy.allow_write {
        return ToolOutcome::error("file-write permission is disabled on this endpoint");
    }
    let Some(raw) = str_arg(args, "path") else {
        return ToolOutcome::error("path is required");
    };
    let Some(content) = str_arg(args, "content") else {
        return ToolOutcome::error("content is required");
    };
    if content.len() > MAX_WRITE_BYTES {
        return ToolOutcome::error(format!("content exceeds {MAX_WRITE_BYTES} bytes"));
    }
    let path = match resolve_path(&ctx.policy, raw) {
        Ok(path) => path,
        Err(err) => return ToolOutcome::error(err.to_string()),
    };
    if bool_arg(args, "createDirs").unwrap_or(true) {
        if let Some(parent) = path.parent() {
            if let Err(err) = std::fs::create_dir_all(parent) {
                return ToolOutcome::error(format!("cannot create {}: {err}", parent.display()));
            }
        }
    }
    let append = bool_arg(args, "append").unwrap_or(false);
    let result = if append {
        use std::io::Write as _;
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut file| file.write_all(content.as_bytes()))
    } else {
        std::fs::write(&path, content.as_bytes())
    };
    match result {
        Ok(()) => ToolOutcome::json(&json!({
            "path": pretty_path(&path),
            "bytesWritten": content.len(),
            "append": append,
        })),
        Err(err) => ToolOutcome::error(format!("cannot write {}: {err}", pretty_path(&path))),
    }
}

async fn run_command(args: &Value, ctx: &ToolContext) -> ToolOutcome {
    if !ctx.policy.allow_shell {
        return ToolOutcome::error("shell permission is disabled on this endpoint");
    }
    let Some(command) = str_arg(args, "command") else {
        return ToolOutcome::error("command is required");
    };
    if command.trim().is_empty() {
        return ToolOutcome::error("command is empty");
    }
    if command.len() > MAX_COMMAND_LEN {
        return ToolOutcome::error("command is too long");
    }
    let timeout = Duration::from_millis(
        args.get("timeoutMs")
            .and_then(Value::as_u64)
            .unwrap_or(30_000)
            .clamp(1_000, 120_000),
    );
    let cwd = match str_arg(args, "cwd") {
        Some(raw) => match resolve_path(&ctx.policy, raw) {
            Ok(path) => path,
            Err(err) => return ToolOutcome::error(err.to_string()),
        },
        None => ctx.policy.workspace.clone(),
    };
    let mut cmd = shell_command(command);
    cmd.current_dir(&cwd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let child = match cmd.spawn() {
        Ok(child) => child,
        Err(err) => return ToolOutcome::error(format!("cannot start command: {err}")),
    };
    match tokio::time::timeout(timeout, child.wait_with_output()).await {
        Ok(Ok(output)) => {
            let stdout = truncate(&decode_output(&output.stdout), MAX_OUTPUT_BYTES);
            let stderr = truncate(&decode_output(&output.stderr), MAX_OUTPUT_BYTES);
            ToolOutcome::json(&json!({
                "exitCode": output.status.code(),
                "timedOut": false,
                "cwd": pretty_path(&cwd),
                "stdout": stdout,
                "stderr": stderr,
            }))
        }
        Ok(Err(err)) => ToolOutcome::error(format!("command failed: {err}")),
        Err(_) => ToolOutcome::error(format!(
            "command timed out after {} ms",
            timeout.as_millis()
        )),
    }
}

#[cfg(windows)]
fn shell_command(command: &str) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new("cmd.exe");
    cmd.args(["/C", command]);
    cmd.creation_flags(0x0800_0000);
    cmd
}

#[cfg(not(windows))]
fn shell_command(command: &str) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new("sh");
    cmd.args(["-c", command]);
    cmd
}

async fn capture_screen(args: &Value, ctx: &ToolContext) -> ToolOutcome {
    if !ctx.policy.allow_screen {
        return ToolOutcome::error("screen-capture permission is disabled on this endpoint");
    }
    let display_id = args
        .get("displayId")
        .and_then(Value::as_i64)
        .map(|v| v as i32);
    let max_width = args
        .get("maxWidth")
        .and_then(Value::as_u64)
        .unwrap_or(1440)
        .clamp(320, 1920) as u32;
    let result = tokio::task::spawn_blocking(move || capture_png(display_id, max_width)).await;
    match result {
        Ok(Ok((png, width, height, display_name))) => ToolOutcome::image(
            png,
            format!("captured {width}x{height} from {display_name}"),
        ),
        Ok(Err(err)) => ToolOutcome::error(err.to_string()),
        Err(err) => ToolOutcome::error(format!("capture task failed: {err}")),
    }
}

fn capture_png(
    display_id: Option<i32>,
    max_width: u32,
) -> anyhow::Result<(Vec<u8>, u32, u32, String)> {
    use md_capture::{list_displays, ScreenCapturer};
    let displays = list_displays()?;
    let display = display_id
        .and_then(|id| displays.iter().find(|display| display.id == id).cloned())
        .or_else(|| displays.iter().find(|display| display.primary).cloned())
        .or_else(|| displays.first().cloned())
        .ok_or_else(|| anyhow::anyhow!("no display available"))?;
    let mut capturer = ScreenCapturer::new(display.id)?;
    let started = std::time::Instant::now();
    let mut frame = None;
    while started.elapsed() < Duration::from_secs(3) {
        if let Some(captured) = capturer.capture()? {
            frame = Some(captured);
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let frame = frame.ok_or_else(|| anyhow::anyhow!("no frame captured"))?;
    let mut width_limit = max_width;
    let mut encoded = None;
    for _ in 0..4 {
        let (rgba, width, height) = to_rgba_scaled(
            &frame.bgra,
            frame.width,
            frame.height,
            frame.stride,
            width_limit,
        );
        let png = encode_png(&rgba, width, height)?;
        encoded = Some((png, width, height));
        if encoded.as_ref().map(|(png, _, _)| png.len()).unwrap_or(0) <= 4_500_000
            || width_limit <= 480
        {
            break;
        }
        width_limit = (width_limit * 3 / 4).max(480);
    }
    let (png, width, height) = encoded.expect("capture is encoded");
    Ok((png, width, height, display.name))
}

fn encode_png(rgba: &[u8], width: u32, height: u32) -> anyhow::Result<Vec<u8>> {
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(rgba)?;
    }
    Ok(png)
}

fn to_rgba_scaled(
    bgra: &[u8],
    width: u32,
    height: u32,
    stride: usize,
    max_width: u32,
) -> (Vec<u8>, u32, u32) {
    let scale = if width > max_width {
        max_width as f32 / width as f32
    } else {
        1.0
    };
    let out_w = ((width as f32 * scale).round() as u32).max(1);
    let out_h = ((height as f32 * scale).round() as u32).max(1);
    let mut rgba = vec![0u8; out_w as usize * out_h as usize * 4];
    for y in 0..out_h {
        let sy = ((y as f32 / scale) as u32).min(height.saturating_sub(1));
        for x in 0..out_w {
            let sx = ((x as f32 / scale) as u32).min(width.saturating_sub(1));
            let src = sy as usize * stride + sx as usize * 4;
            if src + 3 >= bgra.len() {
                continue;
            }
            let dst = (y as usize * out_w as usize + x as usize) * 4;
            rgba[dst] = bgra[src + 2];
            rgba[dst + 1] = bgra[src + 1];
            rgba[dst + 2] = bgra[src];
            rgba[dst + 3] = 255;
        }
    }
    (rgba, out_w, out_h)
}

async fn mouse(args: &Value, ctx: &ToolContext) -> ToolOutcome {
    if !ctx.policy.allow_input {
        return ToolOutcome::error("input permission is disabled on this endpoint");
    }
    let (Some(x), Some(y)) = (
        args.get("x").and_then(Value::as_i64),
        args.get("y").and_then(Value::as_i64),
    ) else {
        return ToolOutcome::error("x and y are required");
    };
    let action = str_arg(args, "action").unwrap_or("click").to_string();
    let delta = args.get("delta").and_then(Value::as_i64).unwrap_or(1) as i32;
    let display_id = args
        .get("displayId")
        .and_then(Value::as_i64)
        .map(|v| v as i32);
    let action_for_result = action.clone();
    let result = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        use md_input::InputInjector;
        let display = pick_display(display_id)?;
        let mut injector = InputInjector::new();
        let (x, y) = (x as i32, y as i32);
        match action.as_str() {
            "move" => injector.mouse(&display, x, y, 0, 0)?,
            "right_click" => {
                injector.mouse(&display, x, y, 0, 0)?;
                injector.mouse(&display, x, y, 2, 0)?;
                injector.mouse(&display, x, y, 0, 0)?;
            }
            "middle_click" => {
                injector.mouse(&display, x, y, 0, 0)?;
                injector.mouse(&display, x, y, 4, 0)?;
                injector.mouse(&display, x, y, 0, 0)?;
            }
            "double_click" => {
                injector.mouse(&display, x, y, 0, 0)?;
                for _ in 0..2 {
                    injector.mouse(&display, x, y, 1, 0)?;
                    injector.mouse(&display, x, y, 0, 0)?;
                    std::thread::sleep(Duration::from_millis(70));
                }
            }
            "scroll" => injector.mouse(&display, x, y, 0, delta.saturating_mul(120))?,
            _ => {
                injector.mouse(&display, x, y, 0, 0)?;
                injector.mouse(&display, x, y, 1, 0)?;
                injector.mouse(&display, x, y, 0, 0)?;
            }
        }
        Ok(())
    })
    .await;
    match result {
        Ok(Ok(())) => {
            ToolOutcome::json(&json!({"ok": true, "action": action_for_result, "x": x, "y": y}))
        }
        Ok(Err(err)) => ToolOutcome::error(err.to_string()),
        Err(err) => ToolOutcome::error(format!("input task failed: {err}")),
    }
}

async fn type_text(args: &Value, ctx: &ToolContext) -> ToolOutcome {
    if !ctx.policy.allow_input {
        return ToolOutcome::error("input permission is disabled on this endpoint");
    }
    let Some(text) = str_arg(args, "text") else {
        return ToolOutcome::error("text is required");
    };
    if text.len() > 100_000 {
        return ToolOutcome::error("text is too long");
    }
    let chars = text.chars().count();
    let text = text.to_string();
    let result = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        use md_input::InputInjector;
        InputInjector::new().text(&text)?;
        Ok(())
    })
    .await;
    match result {
        Ok(Ok(())) => ToolOutcome::json(&json!({"ok": true, "chars": chars})),
        Ok(Err(err)) => ToolOutcome::error(err.to_string()),
        Err(err) => ToolOutcome::error(format!("input task failed: {err}")),
    }
}

async fn hotkey(args: &Value, ctx: &ToolContext) -> ToolOutcome {
    if !ctx.policy.allow_input {
        return ToolOutcome::error("input permission is disabled on this endpoint");
    }
    let keys = args
        .get("keys")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(|key| key.to_lowercase())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if keys.is_empty() || keys.len() > 4 {
        return ToolOutcome::error("keys must contain 1-4 key names");
    }
    let keys_for_result = keys.clone();
    let result = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        use md_input::InputInjector;
        let injector = InputInjector::new();
        let mut modifiers = Vec::new();
        let mut main = None;
        for key in &keys {
            match key.as_str() {
                "ctrl" | "control" => modifiers.push((0x1D, false)),
                "alt" => modifiers.push((0x38, false)),
                "shift" => modifiers.push((0x2A, false)),
                "win" | "meta" | "super" => modifiers.push((0x5B, true)),
                _ => main = Some(key_code(key)?),
            }
        }
        let (code, extended) = main.ok_or_else(|| anyhow::anyhow!("missing main key"))?;
        for (scancode, ext) in &modifiers {
            injector.key(true, *scancode, *ext)?;
        }
        injector.key(true, code, extended)?;
        injector.key(false, code, extended)?;
        for (scancode, ext) in modifiers.iter().rev() {
            injector.key(false, *scancode, *ext)?;
        }
        Ok(())
    })
    .await;
    match result {
        Ok(Ok(())) => ToolOutcome::json(&json!({"ok": true, "keys": keys_for_result})),
        Ok(Err(err)) => ToolOutcome::error(err.to_string()),
        Err(err) => ToolOutcome::error(format!("input task failed: {err}")),
    }
}

fn key_code(key: &str) -> anyhow::Result<(u32, bool)> {
    let code = match key {
        "enter" | "return" => (0x1C, false),
        "esc" | "escape" => (0x01, false),
        "tab" => (0x0F, false),
        "space" => (0x39, false),
        "backspace" => (0x0E, false),
        "delete" | "del" => (0x53, true),
        "up" => (0x48, true),
        "down" => (0x50, true),
        "left" => (0x4B, true),
        "right" => (0x4D, true),
        "home" => (0x47, true),
        "end" => (0x4F, true),
        "pageup" => (0x49, true),
        "pagedown" => (0x51, true),
        "f1" => (0x3B, false),
        "f2" => (0x3C, false),
        "f3" => (0x3D, false),
        "f4" => (0x3E, false),
        "f5" => (0x3F, false),
        "f6" => (0x40, false),
        "f7" => (0x41, false),
        "f8" => (0x42, false),
        "f9" => (0x43, false),
        "f10" => (0x44, false),
        "f11" => (0x57, false),
        "f12" => (0x58, false),
        _ => {
            let bytes = key.as_bytes();
            if bytes.len() == 1 && bytes[0].is_ascii_alphabetic() {
                // Set-1 scancodes are not contiguous for letters.
                const LETTERS: [u32; 26] = [
                    0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32,
                    0x31, 0x18, 0x19, 0x10, 0x13, 0x1F, 0x14, 0x16, 0x2F, 0x11, 0x2D, 0x15, 0x2C,
                ];
                let letter = bytes[0].to_ascii_lowercase();
                (LETTERS[(letter - b'a') as usize], false)
            } else if bytes.len() == 1 && bytes[0].is_ascii_digit() {
                match bytes[0] {
                    b'1'..=b'9' => (0x02 + (bytes[0] - b'1') as u32, false),
                    _ => (0x0B, false),
                }
            } else {
                anyhow::bail!("unsupported key: {key}");
            }
        }
    };
    Ok(code)
}

async fn clipboard(args: &Value, ctx: &ToolContext) -> ToolOutcome {
    let action = str_arg(args, "action").unwrap_or("get").to_string();
    if action == "set" && !ctx.policy.allow_clipboard_write {
        return ToolOutcome::error("clipboard-write permission is disabled on this endpoint");
    }
    let text = str_arg(args, "text").unwrap_or("").to_string();
    let result = tokio::task::spawn_blocking(move || -> anyhow::Result<Option<String>> {
        let mut clipboard = arboard::Clipboard::new()?;
        if action == "set" {
            clipboard.set_text(text)?;
            Ok(None)
        } else {
            Ok(Some(clipboard.get_text().unwrap_or_default()))
        }
    })
    .await;
    match result {
        Ok(Ok(Some(text))) => ToolOutcome::json(&json!({"text": text, "length": text.len()})),
        Ok(Ok(None)) => ToolOutcome::json(&json!({"ok": true})),
        Ok(Err(err)) => ToolOutcome::error(format!("clipboard error: {err}")),
        Err(err) => ToolOutcome::error(format!("clipboard task failed: {err}")),
    }
}

async fn list_processes(ctx: &ToolContext) -> ToolOutcome {
    if !ctx.policy.allow_read {
        return ToolOutcome::error("process-read permission is disabled on this endpoint");
    }
    let result = tokio::task::spawn_blocking(|| -> anyhow::Result<Value> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let output = std::process::Command::new("tasklist")
                .args(["/FO", "CSV", "/NH"])
                .creation_flags(0x0800_0000)
                .output()?;
            let text = String::from_utf8_lossy(&output.stdout);
            let mut processes = Vec::new();
            for line in text.lines().take(400) {
                let fields = line
                    .split("\",\"")
                    .map(|field| field.trim_matches('"').to_string())
                    .collect::<Vec<_>>();
                if fields.len() < 5 {
                    continue;
                }
                processes.push(json!({
                    "name": fields[0],
                    "pid": fields[1].parse::<u32>().ok(),
                    "session": fields[2],
                    "memory": fields[4],
                }));
            }
            Ok(json!({"processes": processes, "count": processes.len()}))
        }
        #[cfg(not(windows))]
        {
            Ok(json!({"processes": [], "count": 0}))
        }
    })
    .await;
    match result {
        Ok(Ok(value)) => ToolOutcome::json(&value),
        Ok(Err(err)) => ToolOutcome::error(err.to_string()),
        Err(err) => ToolOutcome::error(format!("process task failed: {err}")),
    }
}

fn pick_display(display_id: Option<i32>) -> anyhow::Result<md_capture::DisplayInfo> {
    let displays = md_capture::list_displays()?;
    display_id
        .and_then(|id| displays.iter().find(|display| display.id == id).cloned())
        .or_else(|| displays.iter().find(|display| display.primary).cloned())
        .or_else(|| displays.first().cloned())
        .ok_or_else(|| anyhow::anyhow!("no display available"))
}

fn resolve_path(policy: &ToolPolicy, raw: &str) -> anyhow::Result<PathBuf> {
    let raw = PathBuf::from(raw);
    let candidate = if raw.is_absolute() {
        raw
    } else {
        policy.workspace.join(raw)
    };
    let workspace =
        std::fs::canonicalize(&policy.workspace).unwrap_or_else(|_| policy.workspace.clone());
    // Walk up to the nearest existing ancestor, canonicalize that, then re-attach
    // the missing tail. This keeps `..` and mixed separators from escaping.
    let mut existing = candidate.as_path();
    let mut tail = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name() else {
            anyhow::bail!("cannot resolve path: {}", candidate.display());
        };
        tail.push(name.to_os_string());
        let Some(parent) = existing.parent() else {
            anyhow::bail!("cannot resolve path: {}", candidate.display());
        };
        existing = parent;
    }
    let mut resolved = std::fs::canonicalize(existing)?;
    for part in tail.iter().rev() {
        resolved.push(part);
    }
    if !within(&resolved, &workspace) {
        anyhow::bail!(
            "path is outside the allowed workspace: {}",
            resolved.display()
        );
    }
    Ok(resolved)
}

fn within(path: &Path, root: &Path) -> bool {
    let normalize = |value: &Path| {
        value
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    let path = normalize(path);
    let root = normalize(root);
    path == root || path.starts_with(&format!("{root}\\"))
}

fn decode_output(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => encoding_rs::GBK.decode(bytes).0.into_owned(),
    }
}

fn pretty_path(path: &Path) -> String {
    let text = path.display().to_string();
    text.strip_prefix("\\\\?\\").unwrap_or(&text).to_string()
}

fn truncate(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n… ({} bytes truncated)", &text[..end], text.len() - end)
}

fn str_arg<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str)
}

fn bool_arg(args: &Value, name: &str) -> Option<bool> {
    args.get(name).and_then(Value::as_bool)
}

pub fn initialize_result(params: &Value) -> Value {
    let requested = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or(LATEST_PROTOCOL_VERSION);
    let version = if SUPPORTED_PROTOCOL_VERSIONS.contains(&requested) {
        requested
    } else {
        LATEST_PROTOCOL_VERSION
    };
    json!({
        "protocolVersion": version,
        "capabilities": {"tools": {"listChanged": false}},
        "serverInfo": {
            "name": SERVER_NAME,
            "title": SERVER_TITLE,
            "version": env!("CARGO_PKG_VERSION"),
        },
        "instructions": "MeshDesk controls a desktop over an encrypted session. Tools accept target=\"local\" (this endpoint's machine) or target=\"remote\" (the active outgoing session). Read files and capture the screen before modifying anything; confirm destructive shell or input actions with the user. File paths are restricted to the configured workspace."
    })
}

pub fn tools_list_result() -> Value {
    json!({"tools": tool_specs()})
}

pub fn tool_call_result(outcome: &ToolOutcome) -> Value {
    serde_json::to_value(outcome).unwrap_or_else(|_| json!({"content": [], "isError": true}))
}

pub fn rpc_error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": message.into()}
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_valid_schema() {
        let specs = tool_specs();
        assert!(specs.len() >= 10);
        for spec in specs {
            assert!(spec["name"].as_str().unwrap_or("").starts_with("meshdesk_"));
            assert_eq!(spec["inputSchema"]["type"], "object");
            assert!(spec["description"].as_str().unwrap().len() > 10);
        }
    }

    #[test]
    fn initialize_negotiates_protocol() {
        let value = initialize_result(&json!({"protocolVersion": "2025-06-18"}));
        assert_eq!(value["protocolVersion"], "2025-06-18");
        assert_eq!(value["serverInfo"]["name"], "meshdesk");
        let fallback = initialize_result(&json!({"protocolVersion": "old"}));
        assert_eq!(fallback["protocolVersion"], LATEST_PROTOCOL_VERSION);
    }

    #[test]
    fn paths_cannot_escape_workspace() {
        let root = std::env::temp_dir().join("meshdesk-mcp-test");
        let _ = std::fs::create_dir_all(&root);
        let policy = ToolPolicy::read_only(root.clone());
        assert!(resolve_path(&policy, "file.txt").is_ok());
        assert!(resolve_path(&policy, "../outside.txt").is_err());
    }

    #[test]
    fn mixed_separators_stay_inside_workspace() {
        let root = std::env::temp_dir().join("meshdesk-mcp-mixed");
        let _ = std::fs::create_dir_all(&root);
        let policy = ToolPolicy::read_only(root.clone());
        assert!(resolve_path(&policy, r"nested\new\file.txt").is_ok());
        assert!(resolve_path(&policy, "nested/../escape.txt").is_ok());
        assert!(resolve_path(&policy, r"..\escape.txt").is_err());
    }

    #[test]
    fn hotkey_scancodes_match_set1() {
        assert_eq!(key_code("a").unwrap(), (0x1E, false));
        assert_eq!(key_code("c").unwrap(), (0x2E, false));
        assert_eq!(key_code("q").unwrap(), (0x10, false));
        assert_eq!(key_code("z").unwrap(), (0x2C, false));
        assert_eq!(key_code("1").unwrap(), (0x02, false));
        assert_eq!(key_code("0").unwrap(), (0x0B, false));
        assert_eq!(key_code("up").unwrap(), (0x48, true));
    }

    #[test]
    fn unauthorized_tools_fail_closed() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let ctx = ToolContext::new(ToolPolicy::read_only(std::env::temp_dir()), json!({}));
        let outcome = runtime.block_on(execute(
            "meshdesk_run_command",
            &json!({"command": "echo hi"}),
            &ctx,
        ));
        assert!(outcome.is_error);
        let mut policy = ToolPolicy::read_only(std::env::temp_dir());
        policy.allow_read = false;
        let read_ctx = ToolContext::new(policy, json!({}));
        let outcome = runtime.block_on(execute(
            "meshdesk_read_file",
            &json!({"path": "x.txt"}),
            &read_ctx,
        ));
        assert!(outcome.is_error);
        let outcome = runtime.block_on(execute(
            "meshdesk_write_file",
            &json!({"path": "x.txt", "content": "x"}),
            &ctx,
        ));
        assert!(outcome.is_error);
    }
}
