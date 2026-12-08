# MeshDesk 0.3.1 — compiled binaries

| File | Purpose |
|---|---|
| `MeshDesk-0.3.1-windows-x64.exe` | Windows desktop client (remote desktop + SSH + MCP) |
| `md-mcp-0.3.1-windows-x64.exe` | MCP stdio bridge for Claude Desktop / Cursor / Claude Code |
| `md-server-0.3.1-windows-x64.exe` | Standalone signaling server |

Verify downloads with `SHA256SUMS.txt`.

Highlights: BT.709 color correction for H.264/H.265, refresh matching (default 60 FPS),
relative/locked mouse mode, SSH terminal with quick commands, and EasyTier/N2N/FRP/signaling
diagnostics. MeshDesk does not auto-start sidecar binaries; use **网络接入 → 诊断连接** to check
relay reachability, process presence and virtual adapters.
