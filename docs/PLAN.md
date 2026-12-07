# MeshDesk — Implementation Plan

> Status: living document. This plan reflects the code that exists in this repository.
> License path used for implementation: **A2 — clean-room / no AGPL code copied** (see ADR 0001).

## 1. Reference behavior studied (read-only)

RustDesk 1.5.4 sources were read for behavior, **not copied**:

- `libs/base/protos/message.proto` — shape of a session protocol; we wrote a much smaller `proto/control.proto`.
- `src/rendezvous_mediator.rs` — state machine RegisterPeer → PunchHoleRequest → RequestRelay; informs future signaling work.
- `src/client.rs` — SignedId → PublicKey → symmetric encryption handshake ordering; our handshake is an independent X25519 + Ed25519 design.
- `src/server/connection.rs` — permission/login/video/input dispatch concepts.
- `libs/scrap/src/dxgi/*`, `libs/enigo/src/*` — platform API choices (DXGI Desktop Duplication, SendInput). Implementation here is independent.
- `src/lan.rs` — UDP peer discovery idea; our packet format, ports and lifecycle differ.
- `src/port_forward*.rs`, `libs/base/src/fs.rs` — read for architecture context only; not implemented in v1.

No RustDesk source code, protocol messages, or assets are included in this repository.

## 2. Module map

```
crates/md-core        identity, device code, crypto, framing, protobuf, settings/state
crates/md-transport   TCP encrypted channel + handshake (controller/host)
crates/md-capture     Windows DXGI Desktop Duplication + cursor compositing + display list
crates/md-codec       BGRA → I420 conversion, OpenH264 H.264 encoder
crates/md-input       SendInput mouse/keyboard injection (absolute virtual-desktop mapping)
crates/md-underlay    UDP LAN discovery, local address helpers
crates/md-cli         headless host / controller / selfcheck (CI & diagnostics)
apps/desktop          Tauri 2 shell + React UI + app runtime (host service, controller, media bridge)
server/md-server      optional signaling registry (`/healthz`, `/v1/version`, `/v1/signal`)
```

Dependencies point downward only: app → transport/capture/codec/input/underlay → core.
`md-core` has no UI, network or platform-heavy dependencies.

## 3. Protocol as implemented

### 3.1 Framing

8-byte header: `ver u8 = 1 | type u8 | flags u16be | len u32be` (len includes header, max 8 MiB).
All frames after `Hello`/`HelloAck` are NaCl `secretbox` (XSalsa20-Poly1305) encrypted.
Nonce: `[direction u8][counter u64 LE][zeroes]`, independent counter per direction, strict
in-order replay rejection.

### 3.2 Handshake

```
Controller                                  Host
Hello(device_pub, eph_c, nonce_c)  ───────►
                                   ◄─────── HelloAck(pub_h, eph_h, nonce_h, sig_h)
verify sig_h over BLAKE2b(transcript)
K = X25519(eph_c, eph_h)
key = BLAKE2b-256(K ‖ nonce_c ‖ nonce_h ‖ pk_c ‖ pk_h ‖ "md-v1")
SAS = 6 decimal digits from BLAKE2b("meshdesk-sas" ‖ pk_c ‖ pk_h)
```

Handshake timeout is 10 s (client and host), TCP connect timeout 3 s, up to 8 concurrent
host handshakes (semaphore), per-IP password lockout after 5 failures for 10 minutes.

### 3.3 Auth / session

`AuthRequest` → operator approval on the host (SAS shown on both ends) → `AuthResponse(PeerInfo)`.
The host never accepts a session silently: the local UI must approve within 60 s.
`StartSession` → `SessionAccepted` → H.264 video frames + encrypted control messages.
`Ping/Pong`, `Bye`, `ClipboardData`, `SelectDisplay`, `Quality` are implemented end to end.

Deviations / clarifications:

- `KeyEvent.mode` carries `"scancode"` or `"scancode-ext"` because the proto has no separate
  extended-key flag. Hosts treat known E0 scancodes as extended as a fallback.
- View-only is enforced on the controller (it stops sending input) and on the host
  (it ignores input if the approved permission is `view`).
- `ClipboardData` is text/plain only, ≤ 1 MB, sequence tracked to avoid echo loops.
- Media header reserved bytes are not used; resolution is signalled by the H.264 SPS.

### 3.4 Device code and virtual IP

Device code: 12 Base32 data chars (alphabet excludes I/O/0/1) + 6 checksum chars,
derived from BLAKE2b(pubkey). The full 18-char code is shown grouped in 6s.

The spec's claim that the peer virtual IP can be derived from a 12-char code hash of the
public key is not cryptographically possible. MeshDesk instead derives the EasyTier/N2N host
from the code itself (BLAKE2b of the normalized 18-char code). Both sides know the code, so
they compute the same `10.126.x.y` / `10.127.x.y`. This is documented in ADR 0002.

## 4. Underlay selection (implemented subset)

Connection candidates, in priority order:

1. `cache` — last successful address (≤ 7 days), from local state.
2. `lan` — peer discovered via UDP broadcast on port 21118 (payload includes code/name/port).
3. `direct` — user supplied `IP:port`.
4. `ipv6` — user supplied `[v6]:port`.
5. `easytier` / `n2n` — deterministic virtual IP when enabled.
6. FRP/relay/rendezvous — protocol placeholders; no sidecar/client implementation yet.

Two attempts run concurrently, staggered by 250 ms, 3 s TCP timeout, 10 s handshake timeout;
the first verified HelloAck wins, remaining attempts are cancelled. The session UI shows the
chosen path (`kind/label/addr/rtt`) and per-candidate states during probing.

## 5. Milestones

| Milestone | Status | Notes |
|---|---|---|
| M0 skeleton, protocol, CLI loopback | done | `md-cli selfcheck` passes; 11 unit tests + handshake test |
| M1 Windows capture → H.264 → TCP → WebView | done, verified on device | DXGI duplication, OpenH264, WebCodecs render; real 1920×1080 session + input verified |
| M2 clipboard text, multi-display | partial | text clipboard + display list/switch implemented; macOS/Linux capture not implemented |
| M3 underlay matrix | partial | LAN/direct/IPv6/cache/deterministic virtual IP; no sidecar lifecycle |
| M4 N2N/FRP/sidecars/signaling client/relay | partial | optional signaling registry server; no client registration, no relay |
| M5 hardening/packaging | partial | release exe builds; installer config present; fuzzing, auto-update, tray, autostart not done |

## 6. Known risks

- WebCodecs H.264 decode availability depends on the installed WebView2; there is a visible
  error state if unsupported.
- DXGI Desktop Duplication fails under some RDP/VM/secure-desktop situations; the app surfaces
  a capture error but has no GDI fallback yet.
- Software H.264 at high resolutions is CPU heavy; 1080p30 is the target, quality presets
  adjust fps/bitrate. No hardware encoding yet.
- Sidecars (EasyTier/N2N/frpc) are not bundled. Their settings are stored and their virtual IPs
  are deterministic, but the processes are not started by the client yet.
- Only one outgoing and one incoming session at a time; no audio, file transfer, 2FA, mobile
  clients, auto-update or tray integration yet.
- The signaling server stores the registry in memory and has no auth/quotas; it is optional and
  not used by the desktop client.
