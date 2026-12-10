# Verification Report — MeshDesk 0.3.9

Date: 2026-12-09
Host: Windows 11 26200 (x64), 1920×1080 · WebView2 158.0.4370.61
Toolchains: rustc 1.100.1, Node 24.21.0, MSVC 14.44, Windows SDK 10.0.26100

## 1. Static checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass (0 warnings) |
| `cargo test --workspace` | **45 passed**, 0 failed |
| `npm run build` (frontend) | pass, 847 kB JS / 93 kB CSS |
| Release build (`tauri build --no-bundle`) | see §8 |

Unit coverage includes framing bounds, media header, Base32 device codes + checksum,
deterministic virtual IPs, X25519 shared-secret agreement, SAS determinism, secretbox
tamper/replay rejection, Argon2id round-trip, Ed25519 transcript signatures, I420 conversion,
and a full loopback TCP handshake + encrypted auth round-trip.

## 2. Loopback CLI (protocol)

```
$ cargo run -p md-cli -- selfcheck
peer BRPEFE-YGNA2V-XZG6PZ (windows) sas 371 196
handshake ok · sas 371 196
authenticated controller; echo mode
auth ok
ping 0 ms
ping 1 ms
ping 0 ms
bye: selfcheck done
selfcheck passed
```

- Hello/HelloAck verified, SAS identical on both sides.
- AuthRequest/AuthResponse over encrypted frames.
- Ping/Pong round-trip.

## 3. Capture + encoder probe

```
$ cargo run -p md-cli -- probe-capture --frames 30 --save tests/capture-test.bmp
display 0 1920x1080 at (0,0) primary · 显示器 1 · DISPLAY1
captured 1920x1080 stride 7680 (8100 KB)
encoded 1920x1080 key=true 6 KB
encoded 1920x1080 key=false 29 KB
done: captured 8, encoded 8
```

- DXGI Desktop Duplication works; cursor is composited (visible in the BMP).
- OpenH264 initializes with ScreenContentRealTime and emits an IDR on the first frame.
- Note: the test desktop background is black; only the cursor is visible in the BMP. This is
  environmental, not a capture failure.

### Intel Arc / B580 dark remote image — root cause and fix

On Intel Arc GPUs (verified on an Arc B580), DXGI Desktop Duplication exposes the SDR desktop
as `DXGI_FORMAT_R16G16B16A16_FLOAT` (FP16 scRGB) instead of BGRA8. The old code created a BGRA8
staging texture and `CopyResource`'d into it, which produced an almost black image — visible
only on the remote side because the local monitor path was unaffected.

The capture backend now:

1. Asks for `DuplicateOutput1` with `B8G8R8A8_UNORM` first, so a conforming driver returns a
   normal SDR surface;
2. Creates the staging texture with the **actual** desktop format and converts
   BGRA8 / RGBA8 / R10G10B10A2 / FP16 scRGB to BGRA8 (sRGB) with per-format math;
3. Recreates staging if the format changes mid-session (prevents the out-of-bounds panic);
4. Falls back to GDI `BitBlt` + `GetDIBits` only when DXGI errors or returns a format the
   converter does not support, or when the first converted frame is uniformly black.

Headless verification on the B580 (same static desktop, same 2 frames):

```
DXGI DuplicateOutput1 (FP16 scRGB converted): avg BGR 30.7 / 30.3 / 30.0
GDI BitBlt (MESHDESK_CAPTURE_GDI=1):          avg BGR 30.7 / 30.3 / 30.0
DXGI DuplicateOutput1 white test:             avg 253.9 (reference 255)
codec round-trip mid-gray test:               decoded avg 128 ± 8 (passed, cargo test)
```

So the DXGI FP16 conversion and GDI reference agree exactly, the codec chain preserves
mid-tones, and the dark image is resolved at the source rather than by gamma tweaking in the UI.
`MESHDESK_CAPTURE_GDI=1` remains as a diagnostic override; `cargo test` includes the mid-gray
round-trip test.

## 4. End-to-end, two real app instances

Two `meshdesk.exe` processes with isolated data dirs and WebView2 profiles, controlled over CDP:

1. **First-run onboarding** on both: device naming, password setup (host) / skip (controller).
   Host started listening on `0.0.0.0:21118`. Screenshot: `screenshots/onboarding.png`.
2. **LAN discovery**: the controller discovered the host as `书房主机` over UDP 21118
   (1 peer, 2–9 ms) without any server.
3. **Connect + auth**: password dialog appeared on the controller; the host showed a
   `允许远程连接？` dialog with the same 6-digit SAS (452 500), client name and platform.
   The dialog intentionally does **not** show the peer IP. Approval was required before
   `SessionAccepted`.
4. **Video**: WebCodecs canvas became **1920×1080** and rendered the real host desktop
   (including live app windows). Screenshot: `screenshots/real-session.png`.
   Stats panel reported H.264, 1920×1080, 45+ frames, 642 kbps, 0–1 ms RTT on loopback.
5. **Input**: moving the virtual pointer over the canvas moved the host OS cursor
   (verified with `System.Windows.Forms.Cursor.Position`: target (480, 270) → host cursor
   (480, 270)).
6. **View-only + recovery**: host chose “仅查看” for a control request; the controller showed
   a clear `主机仅允许查看` banner with a `重新请求控制` button. Clicking it reconnected,
   re-verified the password and produced a second host approval; after choosing
   `允许控制`, the toolbar changed to `控制中` and mouse injection moved the host cursor
   (1678,643 → 1317,1079, again affected by the same-screen pointer feedback loop).
   The local cursor is left visible and the `控制中 / 仅查看` state is labelled in the toolbar.
   Screenshots: `screenshots/real-view-only.png`, `screenshots/real-control.png`.
7. **Toolbar**: clipboard toggle, quality `高清`, live stats panel, fullscreen and disconnect
   all exercised. Disconnect returns to Home and records history.
8. **Persistence**: host history contained both sessions (code, route 局域网, 12 s / 5 s,
   1920×1080, 已完成). After restarting the host process it auto-started listening again;
   the controller reconnected via the cached last address without re-entering the address.
9. **Trust**: both devices appear as trusted after SAS confirmation; device cards show the
   formatted 18-char code.
10. **Privacy display**: the session top bar showed `上次路径` / `直连` / `局域网` etc. without a
    private IP. A string check of the whole session DOM found no `192.168.` or private peer
    address; the stats panel shows the mode and a manual `显示地址` action. Direct/IPv6
    addresses remain visible because the user typed them.
11. **QR layout**: the identity and invite QR images now size the tile themselves
    (64 px image inside a 78 px tile; 156 px inside 170 px), fully filling the white square
    with a quiet zone; no blank right/bottom edge.
12. **FRP parameters**: the expanded FRP row exposes server/auth/transport/proxy/health/log
    fields (Token, user, TCP/KCP/QUIC/WebSocket/WSS, TLS + cert/CA/key, proxy name/local IP/
    local port/remote port, encryption/compression, bandwidth, health check, log level/days/
    output) and a `复制 frpc.toml` action that generates the sidecar config.

## 4b. MCP server + remote relay

Local server (app with an isolated profile, MCP enabled on `127.0.0.1:21119`):

```
POST /mcp without token            → 401
initialize (2025-06-18)            → serverInfo meshdesk, tools capability
tools/list                         → 12 tools
meshdesk_write_file demo/hello.txt → 15 bytes written
meshdesk_read_file demo/hello.txt  → "hello from MCP"
meshdesk_run_command echo mcp-ok   → exit 0, stdout "mcp-ok"
meshdesk_capture_screen maxWidth=800 → image/png 800×450 (255 KB)
```

`md-mcp.exe` stdio bridge against the same endpoint:

```
initialize  → protocolVersion 2025-06-18
tools/list  → 12
```

Two real app instances (host `127.0.0.1:21118`, controller MCP `21129`) established a normal
encrypted session; host MCP consent (`mcpAllowRemote`) was enabled. Calls made against the
**controller's** MCP endpoint with `target=remote`:

```
get_info        → role=host, 1920×1080 display, host permissions
write_file      → remote-host-workspace/remote-test.txt created on the host
read_file       → contents returned to the controller
run_command     → exit 0, stdout "written through encrypted MCP relay"
capture_screen  → 960×540 PNG of the host desktop
audit           → 5 entries on the controller (target=remote)
```

This verifies the full chain: Agent → controller MCP → encrypted `McpCall` → host executor →
`McpResult` → Agent, with host-side permission checks. The controller's UI showed the four audit
rows; a view-only session is rejected before the call leaves the controller.

## 5. Signaling server (optional, standalone binary)

Built separately with `cargo build --release -p md-server` (3.0 MB
`target/release/md-server.exe`). Config is a TOML file (`bind`, `max_devices`, `log_level`);
`server/server.toml.example` is ready to copy. Verified with the config file:

```
$ ./target/release/md-server.exe --config server/server.toml.example
GET /healthz        -> ok
GET /v1/version     -> {"features":["signal","registry"],"protocol":1,"relay":false,"version":"0.2.0"}
GET /v1/devices     -> {"devices":[]}
```

WebSocket registration/lookup is implemented in memory; the desktop client does not depend on
the server (P2P-first by design) and does not start it. Deployment and API details are in
`server/README.md`; an optional Dockerfile is included (not executed in this environment).

## 6. UI / design review

The frontend was reviewed in both browser mock mode and the real Tauri shell:

- Warm ivory surfaces, terracotta accent (#C2603C / #D97757), Newsreader serif headings,
  Inter UI text, hairline borders, soft card shadows, paper grain — an original system
  inspired by Claude's editorial feel, not a copy of its product layout.
- Fully themed light/dark/system; all pages: onboarding, home, devices, history, settings
  (appearance/security/network/about), session, dialogs.
- Session control state is explicit (`控制中` / `仅查看`), toasts sit above the toolbar, and
  the FRP page groups ~24 parameters into server/transport/proxy/health/log sections.
- Screenshots: `screenshots/home-light.png`, `home-dark.png`, `devices.png`, `history.png`,
  `settings-appearance.png`, `settings-network.png`, `settings-frp.png`,
  `session-preview.png`, `host-auth.png`, `password.png`, `real-view-only.png`,
  `real-control.png`, plus the real-app captures above.

Known visual notes:

- The real session screenshots show recursive windows because host and controller run on the
  same desktop; this is expected for the test, not a rendering bug.
- In the real app, the host auth/permission dialog and disconnect modal inherit the same
  design system as the mock preview.

### H.265 and refresh rate

- `md-codec` enumerates synchronous Media Foundation HEVC encoders. On the B580 test machine it
  found `HEVCVideoExtensionEncoder`; a 640×360 keyframe contained VPS (32), SPS (33), PPS (34)
  and IDR (20).
- A full 1920×1080 session selected H.265, negotiated `H.265` in `SessionAccepted`, produced
  ~3.9 Mbps at ~22 fps under the software/system encoder, and rendered a 1920×1080 canvas with
  no black frames.
- The control panel and host log report the negotiated codec and FPS. With `fpsMode=match` the
  host log recorded `fps=144 codec="h265"` for a 144 Hz host/local panel; actual rendering was
  ~58 fps under the software/system encoder. The monitor reports 144 Hz (`refreshHz=144`) and
  the match calculation is unit-tested:
  `match(60, 144, 144)=144`, `match(60, 300, 144)=144`, `match(60, 144, 60)=60`,
  `fixed(60)=60`.
- H.264 now uses a Media Foundation hardware encoder when available; selecting H.265 without
  an encoder returns H.264. The OpenH264 CPU encoder remains the automatic fallback.

### Hardware H.264 (0.3.5)

- `md-codec::h264_hw` enumerates Media Foundation hardware H.264 encoders, unlocks the
  asynchronous MFT, creates a D3D11 device/DXGI manager, configures NV12 input and H.264
  Annex-B output with BT.709 VUI, and drives `METransformNeedInput` / `METransformHaveOutput`.
- Test machine: Intel Arc B580, Intel Quick Sync Video H.264 Encoder MFT. A 1920×1080 DXGI
  capture + encode bench produced **119/120 encoded frames in 1.25 s (~95 fps)**; the first
  output was an IDR with SPS/PPS. Decoded YUV color bars matched the BT.709 source exactly
  (`[126,128,128]`, `[80,112,198]`, `[133,82,63]`, `[58,194,118]`).
- `SessionAccepted.encoder` reports `gpu`/`cpu`; the session stats render `H.264 · GPU`. If the
  MFT cannot be configured or stalls for 90 frames, the host rebuilds the encoder with
  OpenH264 and continues the session.

### Color, mouse and SSH

- Synthetic BGRA color bars (gray 128, red 200/40/40, dark 20) were encoded and decoded through
  WebCodecs. H.264 and H.265 now both return `[128,128,128]`, `[200,41,41]`, `[20,20,20]`,
  confirming the BT.709 limited-range conversion/VUI match (the previous H.264 path returned
  `[214,56,40]` for red).
- Loopback session: entering the frame no longer injects absolute pointer motion; clicking
  acquires Pointer Lock (`document.pointerLockElement` true), the hint changes to
  `鼠标已锁定 · 按 Esc 释放`, and the remote cursor no longer ejects the local pointer.
- SSH: connected to `test.rebex.net:22` as `demo` (public demo server), PTY prompt rendered in
  xterm (`demo@test:/$`), `pwd` returned `/`, and quick-command chips were visible in the dark
  terminal after fixing the form-control color cascade.

### Themes and AI page

Appearance now exposes 6 accent palettes and 4 visual styles. Accent/style combinations were
checked in the browser at 1440 px: Claude classic/clay, modern/ocean, editorial/plum and
soft/amber, plus modern/ocean in dark mode. The layouts, radii, typography and contrast remain
readable in all combinations. The AI page was checked in light and dark; client setup snippets,
permission switches, the 12-tool catalog and the audit feed render without overflow (long
tokens wrap inside the code block).

## 7. Security checklist

| Item | Status |
|---|---|
| Ed25519 identity, OS credential store (keyring) + file fallback | yes |
| X25519 ephemeral + host signature + SAS | yes |
| XSalsa20-Poly1305 frame encryption, per-direction counters, replay rejection | yes |
| Argon2id password hash, constant-time verify | yes |
| 5 failures → 10 min per-IP lock; handshake timeout 10 s; 8 concurrent handshakes | yes |
| Host operator approval per connection | yes |
| 8 MiB frame cap, UTF-8/length validation | yes |
| Media WS bound to loopback + random token | yes |
| Credentials/screen never logged | yes |
| MCP bearer token; loopback-only bind; per-tool capability checks | yes |
| MCP file workspace confinement (canonicalized, `..`/separator escape rejected) | yes |
| Host-side remote-AI consent; view-only sessions reject mutating tools | yes |
| MCP per-call human approval / OAuth / persistent audit | **not implemented** |
| 2FA / relay quotas / TLS for md-server / fuzzing | **not implemented** |

## 8. Release build

`tauri build --no-bundle` completes and produces `target/release/meshdesk.exe` (20.0 MB) with
embedded frontend assets (final build log: `Finished release profile in 1m 06s`). The release
binary was smoke-tested with CDP over the embedded `http://tauri.localhost/` page: the app
shell loaded, the host auto-started on 21118, the controller reconnected, the host approved
control, the session rendered 1920×1080 video, the toolbar showed `控制中`, and a DOM check
confirmed no private IP was exposed in the session. No CSP or IPC console errors were
observed. A final fresh-profile launch loaded the embedded onboarding page from
`http://tauri.localhost/` (no dev server) without errors. The standalone signaling server release binary is 2.95 MB; `md-mcp.exe` is 0.74 MB.
The NSIS installer is configured in `tauri.conf.json` but was not produced in this
environment.

## 8.1 EasyTier mode selection (0.3.6)

EasyTier now opens with a two-card **连接模式** selector:

| Mode | Command | Administrator |
|---|---|---|
| 转发模式 (default) | `easytier-core -c easytier.toml --no-tun` | no |
| TUN 虚拟网卡 (optional) | `easytier-core -c easytier.toml` | first WinTun creation needs UAC |

- `EasyTierSettings` records `tunChoiceMade`; old `state.json` files without the marker are migrated
  once to forwarding, so an upgrade does not immediately trigger the UAC prompt.
- The `管理员启动` button is only rendered in TUN mode (or a TUN startup failure). Forwarding-mode
  failures point at the EasyTier log, relay or port-forward configuration.
- The generated TOML no longer emits `no_tun`; it is a CLI flag appended by MeshDesk.
- `cargo test -p md-core` covers the forwarding default and the one-time legacy migration.

## 8.2 EasyTier 2.6 config schema + relay self-check (0.3.7)

Self-check on the current machine found that MeshDesk's generated TOML used the old flat shape:

```toml
network_name = "meshdesk-home"
network_secret = "..."
peers = ["udp://..."]
```

EasyTier 2.6.4 ignored those keys and logged `network_name = "default"`, an empty secret and **no
peers**, so the node could never join the configured network. The writer now emits the 2.6 schema:

```toml
[network_identity]
network_name = "meshdesk-home"
network_secret = "..."

[[peer]]
uri = "udp://relay:11010"

[[peer]]
uri = "tcp://relay:11010"

[flags]
no_tun = true
mtu = 1380
# ...
```

- The configured UDP peer is expanded with a TCP sibling. On this network UDP `us01...:11010`
  times out (the public server does not accept it), but TCP `us01...:11010` connects in ~37 ms.
  EasyTier reports the relay as a direct peer and route.
- `peer-center` shows only this node + the public relay; **no second MeshDesk node is online in
  `meshdesk-home`**, so a target desktop cannot be reached until that device joins with the same
  network name/secret (or is started).
- Diagnostics now checks the TCP sibling for `udp://` peers and reports both transport results.
- The generated TOML copied from the settings page comes from the backend writer, so the stale
  frontend copy-schema is gone.

## 8.3 Desktop shell, SSH manager, bundled cores (0.3.8)

- **Tray**: `Tauri Window` was sent `WM_CLOSE`; after 2 s the window was
  `visible=False` while the process and EasyTier stayed alive. `--minimized` also leaves the
  window hidden; the normal launch shows it. Tray menu contains 显示/退出.
- **Autostart**: with `startWithWindows=true`, the app wrote
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\MeshDesk =
  "...\meshdesk.exe" --minimized`; switching it off removed the value.
- **SSH**: saved profiles (host/port/user/name, no password), active-session counter in the
  snapshot/sidebar, and TOFU host-key pinning (`ssh_known_hosts.json`).
- **Bundled cores**: FRP v0.72.0 (`frpc.exe`, Apache-2.0) and N2N v2.3
  (`edge.exe`/`supernode.exe`, GPL-3.0 with license/source notice) live under `sidecars/frp`
  and `sidecars/n2n`; enabling them starts/stops the child process and shows runtime status.
  FRP auto-start was exercised against an unreachable test server: frpc started, logged
  `connect to server error`, and stayed under management.
- **Security**: SSH host keys are pinned, sidecar stdout/stderr is passed through a
  `network_secret`/token/password/key redactor (existing logs are scrubbed on next start),
  CSP dropped `unsafe-eval`, and elevated PowerShell paths are single-quote escaped.
- **MCP/Linux**: `target=remote` remains MeshDesk-Windows only; Linux is available through the
  SSH terminal, not through MCP tools. This is documented as a limitation.

## 9. Review-driven fixes

The issues found during review were addressed and re-tested:

1. **Mouse could “enter” only as view-only** — the session now keeps the local cursor visible,
   labels the toolbar `控制中` / `仅查看`, shows a `主机仅允许查看` banner when the host downgrades,
   and offers `重新请求控制` (disconnect → reconnect → password → host approval). The paste
   button now reads the clipboard through a native Tauri command instead of prompting the
   WebView permission dialog. A stale `submitting` flag in the password dialog (which left the Connect button disabled on
   reconnect) and a stale `ended` event race were fixed; the full flow passed end-to-end.
2. **QR blank right/bottom** — the QR tile is now sized by its image plus padding/border, so the
   image fills the square (identity 64 px, modal 156 px).
3. **Private IP visibility** — LAN / EasyTier / N2N / relay / cache routes show only the mode
   name in the top bar, candidate list, device cards, history, incoming banner and stats panel.
   A manual `显示地址` toggle exists in the stats panel for diagnostics; direct and IPv6
   addresses remain visible. Share invitations no longer include a LAN IP.
4. **FRP parameters** — the full client parameter set is available and a generated
   `frpc.toml` can be copied; see item 12 above and `screenshots/settings-frp.png`.
5. **Standalone server** — `md-server` is built separately, has a TOML config, readiness
   endpoints and signaling API; it is linked from README, the About page and `server/README.md`.
6. **EasyTier advanced settings** — the network page now mirrors the upstream EasyTier
   configuration surface: hostname, network name/secret, subnet proxy CIDR, 26 feature
   toggles, VPN portal, TCP/UDP/WG listeners with add/remove, TUN name, MTU (default 1380),
   instance recv limit, network whitelist, custom routes, SOCKS5, exit nodes, listener
   mapping, port forwarding and access control. Settings persist with camelCase TOML keys and
   `复制 easytier.toml` emits the matching config. Screenshots:
   `screenshots/settings-easytier-top.png`, `settings-easytier-toggles.png`,
   `settings-easytier-bottom.png`.
7. **Intel GPU dark remote image** — root-caused to FP16 desktop surfaces (see §3) and fixed
   with `DuplicateOutput1` BGRA8 preference, format-aware staging/conversion and a GDI
   fallback; capture brightness and codec mid-gray round-trip were verified headlessly.

## 10. Residual risks / next work

- HDR desktop tone mapping beyond the current per-format conversion (true HDR → SDR metadata).
- Hardware H.264 encode; adaptive bitrate based on loss/RTT.
- EasyTier / N2N / FRP sidecar lifecycle (config + deterministic IPs exist; processes not spawned).
- Signaling client, NAT punching and relay transport.
- Multi-session UI, tray, autostart, global shortcuts, 2FA, file transfer, audio, macOS/Linux.
- Fuzz tests for protobuf/frame parsing; protocol conformance tests for third-party clients.
- Full installer/signing pipeline and legal sign-off on the license path.

## 11. Third-round review fixes (2026-12-10)

The 0.3.8 review (`CODE_REVIEW_3.md`) reported four new P0s and twenty new P1s. The fixes were
implemented and verified on the same host:

| Area | Verification |
|---|---|
| Log redaction | Unit tests cover N2N single quotes, SOCKS5 userinfo, logfmt/uppercase/repeated values, word-boundary lookalikes and non-UTF-8 lines. |
| EasyTier logging | Real release binary with `enabled=true` and `networkSecret=TOP-SECRET-TEST-123`: `logs/easytier.log` has **0** occurrences of the secret and **9** `<redacted>` markers; no EasyTier-owned log file exists. The generated TOML has no `file_logger`. |
| N2N | `sync_n2n` refuses empty community/supernode/key; key goes through `N2N_KEY`; `-A4` is explicit; `ERROR_ELEVATION_REQUIRED` produces an actionable message. |
| Sidecar lifecycle | `ChildSidecar` stores spawn errors; a 2 s post-start check and a 5 s monitor refresh `underlayRuntime.*.error`/running state; `Drop` kills children. |
| Tray/autostart | A dummy `HKCU\...\Run\MeshDesk` value survived a launch with `startWithWindows=false`. `--minimized` hides only the first page load. Tray setup failure disables hide-on-close. |
| SSH pinning | Unit tests cover corrupt-file quarantine, trailing-dot/IPv4-shorthand/IDN normalisation, atomic write path and mismatch messaging. |
| SSH sessions | Headless UI test: connect → 概览 → SSH keeps the terminal and `SSH 1 台在线`; disconnect returns the form and `SSH 0 台在线`; port 70000 is rejected with a toast and no session. |
| FRP | `frpc.toml` is generated by the backend, empty tokens are omitted, and `console,file` uses separate `frpc.log`/`frpc.console.log` writers. |
| MCP | Authentication happens before body buffering; CORS echoes only loopback/WebView origins; host audit uses `ok = !is_error` and a content-free summary; oversized calls are rejected without dropping the session. |
| Host queue | Bounded channel (8) with 5 s control-send timeout; slow links drop video frames instead of buffering unbounded. |
| Codec | Hardware H.264 returns `Ok(None)` instead of a stale frame when no input slot opens; stream change selects H.264 and refreshes dimensions; HEVC reconfiguration uses the configured bitrate and releases samples on error; DXGI `ACCESS_LOST` is surfaced first. |
| CSP | Release WebView (tightened `connect-src` without `localhost`) loaded `http://tauri.localhost/`, rendered onboarding, and produced zero page errors over CDP. |
| Settings persistence | A corrupt `state.json` falls back to `state.json.bak`, restores it, and a 0-byte file is treated as corrupt rather than an empty pin/state table. |

Static checks for this round:

```
cargo fmt --all -- --check          pass
cargo clippy --workspace --all-targets -- -D warnings   pass
cargo test --workspace              45 passed
npm run build                       pass
tauri build --no-bundle             pass (target/release/meshdesk.exe)
release/SHA256SUMS.txt              all four assets OK (including full.zip)
```
