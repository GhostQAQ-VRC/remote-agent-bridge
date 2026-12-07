# MeshDesk 0.2.0 — compiled binaries

| File | Size | Purpose |
|---|---|---|
| `MeshDesk-0.2.0-windows-x64.exe` | 17.3 MB | Windows desktop client (host + controller) |
| `md-mcp-0.2.0-windows-x64.exe` | 0.74 MB | MCP stdio bridge for Claude Desktop / Cursor / Claude Code |
| `md-server-0.2.0-windows-x64.exe` | 2.95 MB | Standalone signaling server |

Verify downloads with `SHA256SUMS.txt`.

The desktop client checks
`https://github.com/GhostQAQ-VRC/remote-agent-bridge/releases/latest` on startup and shows a
sidebar badge / About-page prompt when a newer tag is published. Place `md-mcp.exe` next to
`meshdesk.exe` for automatic bridge-path detection, or add it to PATH.

H.265 requires a Windows HEVC Media Foundation encoder on the host and HEVC decoding support in
the client WebView. The client falls back to H.264 when either side is unavailable.
