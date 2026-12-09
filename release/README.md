# MeshDesk 0.3.7 — compiled binaries

| File | Purpose |
|---|---|
| `MeshDesk-0.3.7-windows-x64.exe` | Windows desktop client (remote desktop + SSH + MCP) |
| `md-mcp-0.3.7-windows-x64.exe` | MCP stdio bridge for Claude Desktop / Cursor / Claude Code |
| `md-server-0.3.7-windows-x64.exe` | Standalone signaling server |
| `MeshDesk-0.3.7-windows-x64-full.zip` | Client + MCP bridge + signaling server + bundled EasyTier sidecar |

Verify downloads with `SHA256SUMS.txt`.

EasyTier defaults to forwarding mode (`--no-tun`, no administrator prompt). TUN is optional and
needs UAC once to create WinTun. This build fixes the EasyTier 2.6 TOML schema and adds TCP
fallback for UDP relay peers. The full zip is the recommended portable download.
