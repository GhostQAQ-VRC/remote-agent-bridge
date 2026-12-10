# MeshDesk 0.3.9 — compiled binaries

| File | Purpose |
|---|---|
| `MeshDesk-0.3.9-windows-x64.exe` | Windows desktop client (remote desktop + SSH + MCP) |
| `md-mcp-0.3.9-windows-x64.exe` | MCP stdio bridge for Claude Desktop / Cursor / Claude Code |
| `md-server-0.3.9-windows-x64.exe` | Standalone signaling server |
| `MeshDesk-0.3.9-windows-x64-full.zip` | Client + MCP bridge + server + bundled EasyTier/N2N/FRP |

Verify downloads with `SHA256SUMS.txt`. The `*-full.zip` is a GitHub Release asset and is
gitignored in this repository; download it from the release page before running
`sha256sum -c` locally (the three `.exe` files verify from the tree alone).

Close-to-tray is enabled by default. Start with Windows is available in Appearance and defaults off.
The full zip contains `easytier/`, `n2n/` and `frp/` sidecars and is the recommended portable download.
