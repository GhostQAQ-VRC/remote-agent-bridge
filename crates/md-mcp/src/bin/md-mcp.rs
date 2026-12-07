//! Stdio ↔ Streamable-HTTP bridge so MCP clients that only speak stdio
//! (Claude Desktop, Cursor, Claude Code, …) can use the MeshDesk MCP server.

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

#[tokio::main]
async fn main() {
    let mut url = std::env::var("MESHDESK_MCP_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:21119/mcp".to_string());
    let mut token = std::env::var("MESHDESK_MCP_TOKEN").unwrap_or_default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--url" => {
                if let Some(value) = args.next() {
                    url = value;
                }
            }
            "--token" => {
                if let Some(value) = args.next() {
                    token = value;
                }
            }
            "--token-file" => {
                if let Some(path) = args.next() {
                    token = std::fs::read_to_string(path)
                        .map(|value| value.trim().to_string())
                        .unwrap_or_default();
                }
            }
            "--help" | "-h" => {
                eprintln!(
                    "md-mcp — MeshDesk MCP stdio bridge\n\n\
                     Usage: md-mcp [--url http://127.0.0.1:21119/mcp] [--token TOKEN]\n\
                     Env:   MESHDESK_MCP_URL, MESHDESK_MCP_TOKEN"
                );
                return;
            }
            _ => {}
        }
    }
    if token.is_empty() {
        eprintln!("md-mcp: missing token; pass --token or set MESHDESK_MCP_TOKEN");
        std::process::exit(2);
    }
    let endpoint = match Endpoint::parse(&url) {
        Ok(endpoint) => endpoint,
        Err(err) => {
            eprintln!("md-mcp: invalid URL {url}: {err}");
            std::process::exit(2);
        }
    };

    let stdin = tokio::io::stdin();
    let mut reader = BufReader::new(stdin);
    let mut stdout = tokio::io::stdout();
    loop {
        let Some(message) = read_message(&mut reader).await else {
            break;
        };
        let Ok(value) = serde_json::from_str::<Value>(&message) else {
            emit(
                &mut stdout,
                &json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"parse error"}}),
            )
            .await;
            continue;
        };
        let id = value.get("id").cloned();
        let method = value.get("method").and_then(Value::as_str).unwrap_or("");
        match endpoint.post(&token, &message).await {
            Ok(body) => {
                if !body.trim().is_empty() {
                    let _ = stdout
                        .write_all(format!("{}\n", body.trim()).as_bytes())
                        .await;
                    let _ = stdout.flush().await;
                } else if let Some(id) = id {
                    emit(&mut stdout, &json!({"jsonrpc":"2.0","id":id,"result":{}})).await;
                }
            }
            Err(err) => {
                if let Some(id) = id {
                    emit(
                        &mut stdout,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": {
                                "code": -32000,
                                "message": format!("MeshDesk MCP unavailable ({method}): {err}")
                            }
                        }),
                    )
                    .await;
                }
            }
        }
    }
}

async fn emit(stdout: &mut tokio::io::Stdout, value: &Value) {
    let _ = stdout.write_all(format!("{}\n", value).as_bytes()).await;
    let _ = stdout.flush().await;
}

/// Accept both newline-delimited JSON and LSP-style Content-Length framing.
async fn read_message<R: tokio::io::AsyncBufRead + Unpin>(reader: &mut R) -> Option<String> {
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line).await {
            Ok(0) => return None,
            Ok(_) => {}
            Err(_) => return None,
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.to_ascii_lowercase().starts_with("content-length:") {
            let length = trimmed
                .split(':')
                .nth(1)
                .and_then(|value| value.trim().parse::<usize>().ok())
                .unwrap_or(0);
            let mut blank = String::new();
            let _ = reader.read_line(&mut blank).await;
            let mut body = vec![0u8; length];
            if reader.read_exact(&mut body).await.is_err() {
                return None;
            }
            return String::from_utf8(body).ok();
        }
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            return Some(trimmed.to_string());
        }
        // Ignore unknown framing lines rather than crashing the bridge.
        if trimmed.starts_with("Content-Type:") {
            continue;
        }
    }
}

struct Endpoint {
    host: String,
    port: u16,
    path: String,
}

impl Endpoint {
    fn parse(url: &str) -> Result<Self, String> {
        let rest = url
            .strip_prefix("http://")
            .ok_or_else(|| "only http:// is supported (the MCP server is local)".to_string())?;
        let (authority, path) = match rest.split_once('/') {
            Some((authority, path)) => (authority, format!("/{path}")),
            None => (rest, "/mcp".to_string()),
        };
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) => (host.to_string(), port.parse::<u16>().unwrap_or(21119)),
            None => (authority.to_string(), 21119),
        };
        if host.is_empty() {
            return Err("empty host".into());
        }
        Ok(Self { host, port, path })
    }

    async fn post(&self, token: &str, body: &str) -> Result<String, String> {
        let mut stream = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            TcpStream::connect((self.host.as_str(), self.port)),
        )
        .await
        .map_err(|_| "connect timeout".to_string())?
        .map_err(|err| err.to_string())?;
        let request = format!(
            "POST {} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nAuthorization: Bearer {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            self.path,
            self.host,
            self.port,
            token,
            body.len(),
            body
        );
        stream
            .write_all(request.as_bytes())
            .await
            .map_err(|err| err.to_string())?;
        let mut response = Vec::new();
        tokio::time::timeout(
            std::time::Duration::from_secs(180),
            stream.read_to_end(&mut response),
        )
        .await
        .map_err(|_| "response timeout".to_string())?
        .map_err(|err| err.to_string())?;
        parse_http(&response)
    }
}

fn parse_http(response: &[u8]) -> Result<String, String> {
    let split = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response".to_string())?;
    let headers = String::from_utf8_lossy(&response[..split]);
    let status = headers.lines().next().unwrap_or("");
    if !status.contains(" 200") && !status.contains(" 202") && !status.contains(" 204") {
        let body = String::from_utf8_lossy(&response[split + 4..]);
        return Err(format!("HTTP {}: {}", status.trim(), body.trim()));
    }
    let mut body = response[split + 4..].to_vec();
    let lower = headers.to_ascii_lowercase();
    if lower.contains("transfer-encoding: chunked") {
        body = decode_chunked(&body)?;
    } else if let Some(length) = header_value(&headers, "content-length") {
        body.truncate(length);
    }
    Ok(String::from_utf8_lossy(&body).to_string())
}

fn header_value(headers: &str, name: &str) -> Option<usize> {
    headers.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        if key.trim().eq_ignore_ascii_case(name) {
            value.trim().parse().ok()
        } else {
            None
        }
    })
}

fn decode_chunked(body: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut offset = 0;
    loop {
        let line_end = body[offset..]
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or_else(|| "bad chunk header".to_string())?
            + offset;
        let size = usize::from_str_radix(
            String::from_utf8_lossy(&body[offset..line_end])
                .split(';')
                .next()
                .unwrap_or("")
                .trim(),
            16,
        )
        .map_err(|_| "bad chunk size".to_string())?;
        if size == 0 {
            break;
        }
        let start = line_end + 2;
        if start + size > body.len() {
            return Err("short chunk".into());
        }
        out.extend_from_slice(&body[start..start + size]);
        offset = start + size + 2;
        if offset >= body.len() {
            break;
        }
    }
    Ok(out)
}
