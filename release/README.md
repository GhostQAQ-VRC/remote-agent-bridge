# MeshDesk 0.3.5 — compiled binaries

| File | Purpose |
|---|---|
| `MeshDesk-0.3.5-windows-x64.exe` | Windows desktop client (remote desktop + SSH + MCP) |
| `md-mcp-0.3.5-windows-x64.exe` | MCP stdio bridge for Claude Desktop / Cursor / Claude Code |
| `md-server-0.3.5-windows-x64.exe` | Standalone signaling server |
| `MeshDesk-0.3.5-windows-x64-full.zip` | Client + MCP bridge + signaling server + bundled EasyTier sidecar |

Verify downloads with `SHA256SUMS.txt`.

EasyTier v2.6.4 core is bundled under `easytier/` and auto-started by the client. Windows needs
administrator rights once to create the WinTun adapter; failures are reported in 网络接入 → 诊断连接.
The full zip is the recommended download for a portable install.
