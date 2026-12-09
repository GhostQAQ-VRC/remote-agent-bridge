# Changelog

All notable changes to MeshDesk. This project is pre-1.0; interfaces may change.

## [0.3.8] — 2026-12-09

### Added

- **Minimize to tray**: closing the window (title-bar X / Alt+F4) now hides MeshDesk to the
  Windows notification area instead of exiting. The tray menu can restore or quit; the setting
  can be turned off in Appearance.
- **Start with Windows** (default off): an Appearance toggle registers MeshDesk in the current
  user's Run key. Autostart launches with `--minimized`, so it begins in the tray.
- **SSH profiles**: save host/port/username as recurring servers, restore them with one click,
  delete them, and see the number of saved servers plus active SSH sessions in the page header
  and sidebar. Passwords are never persisted.
- **Bundled N2N and FRP**: `edge.exe` / `supernode.exe` (N2N v2.3, GPL-3.0 with license/source
  notice) and `frpc.exe` / `frps.exe` (FRP v0.72.0, Apache-2.0) are included under
  `sidecars/n2n` and `sidecars/frp`. Enabling N2N/FRP now writes config and starts/stops the
  bundled process; runtime status is shown in the underlay rows.

### Security

- SSH now pins the server host key on first use (TOFU, `ssh_known_hosts.json`) and rejects a
  changed fingerprint instead of accepting any key.
- Sidecar logs are streamed through a redactor for `network_secret`, tokens, passwords and keys;
  existing logs are scrubbed on the next start.
- The Tauri CSP no longer allows `unsafe-eval`.
- Elevated EasyTier launch now quotes PowerShell paths correctly.

## [0.3.7] — 2026-12-09

### Fixed

- **EasyTier 2.6 configuration schema**: MeshDesk was writing `network_name`, `network_secret`,
  `peers` and most advanced switches as top-level keys. EasyTier 2.6 silently ignored them and
  started on the default network with no relay peers, which is why the UI stayed at “等待” /
  could not reach the target. The writer now emits:
  - `[network_identity]` with network name/secret
  - `[[peer]] uri = ...`
  - `[flags]` with MTU, no-TUN, smoltcp, P2P and the other EasyTier 2.6 flags
- Configured UDP peers now also get a TCP sibling entry. UDP 11010 is often filtered while the
  relay accepts TCP on the same port; the core keeps whichever connection succeeds.
- Diagnostics test the TCP sibling for `udp://` relay addresses and report both results.
- “复制 easytier.toml” now copies the backend-generated 2.6 document instead of maintaining a
  stale duplicate schema in the frontend.

### Verified

- Corrected config parses with bundled EasyTier 2.6.4 and connects to `us01.225284.xyz:11010`
  over TCP in ~37 ms. The old config produced `network_name = "default"`, empty peers and no
  connection. UDP 11010 still times out from the test network; TCP fallback is required there.

## [0.3.6] — 2026-12-09

### Changed

- EasyTier now shows an explicit two-option **连接模式** selector instead of a buried TUN toggle:
  - **转发模式** is the default: `--no-tun`, no administrator prompt, and the sidecar starts normally.
  - **TUN 虚拟网卡** is an optional switch for bidirectional virtual-IP access; it needs WinTun/UAC.
- Existing settings without a recorded mode are migrated once to forwarding, so upgrading no longer
  triggers the “管理员启动” prompt on startup. Choosing TUN afterwards is persisted.
- The “管理员启动” action is only shown in TUN mode / TUN failures; forwarding errors now point at
  the EasyTier log, relay or port-forward configuration instead of asking for UAC.
- The generated TOML no longer includes `no_tun` (it is a CLI flag); the UI shows the exact
  `easytier-core -c easytier.toml --no-tun` command that MeshDesk runs.

## [0.3.5] — 2026-12-09

### Fixed

- H.264 is now hardware-accelerated by default on Windows: MeshDesk enumerates Media Foundation
  hardware encoders (Intel Quick Sync, NVIDIA/AMD vendor MFTs), feeds D3D11 NV12 textures and
  drives the encoder's asynchronous event model. Previously H.264 always used the OpenH264 CPU
  encoder.
- Automatic fallback: if no hardware MFT can be configured, or it produces no output, the host
  transparently switches to OpenH264 for the same session. Encoder choice is visible in
  Settings → 串流编码 (GPU/CPU) and in the live session stats (`H.264 · GPU`).
- Hardware H.264 keeps the BT.709 limited-range conversion and VUI, so the Intel dark/low-contrast
  regression stays fixed on the GPU path.

### Verified

- Intel Quick Sync H.264 MFT on Intel Arc B580: 1080p capture + encode sustained ~95 fps in the
  headless bench; decoded YUV color bars match the BT.709 source exactly.
- `cargo test --workspace`, clippy and the frontend production build pass.

## [0.3.4] — 2026-12-09

### Changed

- TUN is now an explicit top-level switch (“使用 TUN 虚拟网卡”) in the EasyTier panel, not a
  buried feature toggle or a one-off command button.
- The panel shows the exact sidecar launch arguments MeshDesk generates
  (`easytier-core -c easytier.toml [--no-tun] [--use-smoltcp]`), clarifying that users never type
  a command themselves.
- The temporary “无 TUN 运行” shortcut button was removed; turning the switch off persists the
  no-TUN mode and restarts the sidecar automatically.
- Generated TOML now places `[[port_forward]]` tables after scalar keys/file_logger, matching
  EasyTier's documented schema.

## [0.3.3] — 2026-12-09

### Fixed

- EasyTier **no-TUN mode** now works: `--no-tun` and `--use-smoltcp` are passed as runtime CLI
  flags (they are not TOML fields). The bundled core stays running without administrator rights.
- Diagnostics correctly describe no-TUN semantics: the machine can still be reached through its
  virtual IP, but cannot initiate access to other nodes.
- UI adds “无 TUN 运行” next to the UAC admin action and explains the trade-off.
- Controller port-forward parsing: with no-TUN, `tcp://127.0.0.1:<port>/<target virtual ip>:<port>`
  is used as an EasyTier bootstrap candidate. Generated TOML now emits the documented
  `[[port_forward]]` table (`proto`, `bind_addr`, `dst_addr`).

## [0.3.2] — 2026-12-08

### Added

- Bundled EasyTier v2.6.4 Windows sidecar (`easytier-core.exe`, CLI, WinTun/WinDivert DLLs,
  LGPL-3.0 license/source notice) under `sidecars/easytier/`.
- MeshDesk now writes the EasyTier TOML and starts/stops `easytier-core` automatically with the
  EasyTier toggle; the sidecar status, PID and actionable failure message are exposed in the UI.
- Tauri bundle resources include the EasyTier sidecar; portable builds carry an `easytier/`
  folder next to the executable.
- Diagnostics now reports the bundled core as the running process and still checks relay DNS/TCP,
  virtual adapter and local listeners.

### Notes

- Windows requires administrator rights once to create the WinTun adapter. If TUN creation fails,
  the UI shows an explicit message and a “管理员启动” button that re-launches the bundled core
  through UAC.
- N2N and FRP binaries are still external; only EasyTier is bundled in this release.

## [0.3.1] — 2026-12-08

### Added

- Underlay diagnostics for EasyTier, N2N, FRP and the signaling server: relay TCP/DNS checks,
  sidecar process detection, virtual-IP presence and local listen-port checks, with per-step
  latency and failure details.
- Enabling an underlay automatically runs diagnostics after the settings are saved; the row
  status now shows 待诊断 / 检查通过 / 有失败项 instead of an ambiguous “等待 sidecar”.
- The EasyTier/FRP notes now state that MeshDesk stores and generates configuration but does not
  start sidecar processes itself.

### Fixed

- Removed the fake “测试连接” toast for the signaling server; it now performs real diagnostics.

## [0.3.0] — 2026-12-08

### Added

- SSH terminal client with password authentication, interactive PTY shell, ANSI rendering,
  command history, Ctrl+C/Ctrl+D and a separate command input below the output.
- Configurable quick-command chips above the input, persisted per device with defaults.
- H.265/H.264 color correction: BT.709 limited-range NV12/I420 conversion and matching HEVC
  VUI signalling, verified against synthetic color bars (exact RGB round-trip).
- Relative/locked mouse mode, selected automatically for loopback sessions so the injected
  cursor no longer kicks the same-machine pointer out of the frame. Click to lock, Esc to release;
  the toolbar can switch between absolute and relative modes.

### Fixed

- H.264/H.265 saturation/black-crush on Intel desktops caused by a BT.601 ↔ BT.709 mismatch.
- Mouse entering a loopback control surface and being ejected by its own injected movement.
- Quick-command labels inherited the light-theme ink color inside the dark terminal.

## [0.2.0] — 2026-12-08

### Added

- H.265/HEVC encoding through a Windows Media Foundation synchronous MFT, with WebCodecs
  `hvcC` decoding (VPS/SPS/PPS), keyframe detection and automatic H.264 fallback when no HEVC
  encoder is present.
- Frame-rate controls: default 60 FPS, fixed 30–360 FPS, or “match remote” which takes
  `min(remote refresh, local refresh)` (144→144, remote 300 with a 144 Hz local panel→144).
- Settings → 串流 page with codec capability detection (encoder + WebCodecs decoder) and display
  refresh-rate readout.
- GitHub Releases update feed: startup check, sidebar badge, About-page release notes and
  download link (`GhostQAQ-VRC/remote-agent-bridge`).
- Version bumped to 0.2.0.

### Notes

- H.265 requires a synchronous HEVC MFT on the host and HEVC decoding support in the client
  WebView. The UI reports both capabilities; otherwise the stream falls back to H.264.
- Android and Linux clients are not included in this release.

## [0.1.0] — 2026-12-08

### Added

- Tauri 2 desktop client with a Claude-inspired design system (light / dark / system).
- Six accent palettes (clay, sage, ocean, plum, amber, slate) and four visual styles
  (Claude classic, modern, editorial, soft), all driven by CSS variables and persisted per device.
- First-run onboarding, home dashboard, devices, history, settings (appearance, security,
  network underlays, about), share QR, trusted devices.
- Rust core: MD/1 framing, prost control protocol, Ed25519 identity, X25519 handshake,
  BLAKE2b session keys, XSalsa20-Poly1305 frame encryption, SAS, Argon2id passwords.
- TCP transport with encrypted control/video multiplexing and strict replay protection.
- Windows DXGI Desktop Duplication capture with cursor compositing and multi-display listing.
- OpenH264 H.264 encode, BGRA → I420 conversion, WebCodecs decode + canvas rendering.
- SendInput mouse/keyboard injection with absolute virtual-desktop mapping.
- Host listener with per-connection approval, SAS comparison, 5-attempt lockout and
  concurrent-handshake limits.
- Controller with parallel candidate probing (cache / LAN / direct / IPv6 / EasyTier / N2N),
  automatic failover and a live path display.
- UDP LAN discovery on port 21118 with device code, name, platform and port.
- Text clipboard sync, display switching, quality presets, live FPS/bitrate/RTT stats.
- Local loopback WebSocket media bridge with a per-launch token.
- Built-in Streamable-HTTP MCP server (loopback + bearer token) with 12 desktop tools:
  file list/read/write, shell, screen capture, mouse/keyboard, clipboard, processes, system/session
  info. Every tool accepts `target=local|remote`.
- `md-mcp` stdio bridge for Claude Desktop/Cursor/Claude Code, plus an encrypted `McpCall` /
  `McpResult` control-message relay so a controller-hosted MCP server can operate the remote host.
- MCP permission switches (read/write/shell/input/clipboard), workspace confinement, host-side
  remote-AI consent, in-memory audit feed, and an AI page with client setup snippets.
- Optional signaling server (`md-server`) with health, version and register/lookup WebSocket.
- Headless `md-cli` with host, connect, selfcheck and capture/encode probe commands.
- 25 unit/integration tests, clippy-clean workspace, Playwright visual QA, two-instance
  end-to-end verification, and a controller→host MCP relay test.

### Fixed / refined

- Password dialog local state is reset per handshake; reconnect no longer leaves the Connect
  button disabled.
- Stale `ended` events from a previous session no longer wipe a new session's password prompt.
- Paste uses a native clipboard command, so WebView2 does not show a read-permission prompt.
- QR tiles are sized by their image so the code fills the square (no blank right/bottom edge).
- Local cursor is visible during control; the session toolbar labels `控制中` / `仅查看` and a
  view-only banner can re-request control (reconnect + password + host approval).
- Private underlay addresses (LAN / EasyTier / N2N / relay / cache) are hidden by default;
  the stats panel offers an explicit “显示地址” toggle and share invites contain no IP.
- FRP settings now include auth/token, protocol, TLS, proxy, health check and log parameters,
  plus a “复制 frpc.toml” action.
- EasyTier settings now match the upstream advanced UI: hostname, network, subnet proxy, 26
  feature toggles, VPN portal, TCP/UDP/WG listeners, TUN/MTU, recv limit, whitelist, custom
  routes, SOCKS5, exit nodes, listener mapping, port forwarding and access control
  (“复制 easytier.toml”).
- Intel Arc / B580 remote image no longer renders dark: DXGI FP16 desktop surfaces are handled
  by requesting BGRA8 via `DuplicateOutput1`, converting per-format when needed, and falling
  back to GDI when DXGI is non-SDR or fails; staging is recreated on format changes.
- Added an H.264 mid-gray round-trip test to guard capture/encode/decode contrast.
- `md-server` is a standalone, separately built binary with TOML config and its own README.
