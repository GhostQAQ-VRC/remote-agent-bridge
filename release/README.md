# MeshDesk 0.3.6 — compiled binaries

| File | Purpose |
|---|---|
| `MeshDesk-0.3.6-windows-x64.exe` | Windows desktop client (remote desktop + SSH + MCP) |
| `md-mcp-0.3.6-windows-x64.exe` | MCP stdio bridge for Claude Desktop / Cursor / Claude Code |
| `md-server-0.3.6-windows-x64.exe` | Standalone signaling server |
| `MeshDesk-0.3.6-windows-x64-full.zip` | Client + MCP bridge + signaling server + bundled EasyTier sidecar |

Verify downloads with `SHA256SUMS.txt`.

EasyTier defaults to forwarding mode (`--no-tun`, no administrator prompt). TUN is optional and
needs UAC once to create WinTun. EasyTier v2.6.4 core is bundled under `easytier/` and started
automatically by the client. The full zip is the recommended portable download.
