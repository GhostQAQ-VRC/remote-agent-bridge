# md-server — optional standalone signaling server

`md-server` is a separate binary. It is **not required** for MeshDesk to work: direct addresses,
LAN discovery, IPv6 and virtual LAN underlays work without it. Run it only when you want a
device-code directory / rendezvous point across networks.

## Build

```bash
cargo build --release -p md-server
# Windows:  target/release/md-server.exe
# Linux/macOS: target/release/md-server
```

## Run

```bash
# bind address as the only argument
target/release/md-server 0.0.0.0:21116

# or use a TOML config file
target/release/md-server --config server/server.toml.example
```

`server.toml`:

```toml
bind = "0.0.0.0:21116"
max_devices = 10000
log_level = "info"
```

- `bind` — listening address (overridden by the positional argument if both are given)
- `max_devices` — in-memory registry cap; the oldest entry is evicted when full
- `log_level` — tracing filter (`trace`, `debug`, `info`, `warn`, `error`)

## HTTP / WebSocket API

| Endpoint | Description |
|---|---|
| `GET /healthz` | `ok` |
| `GET /v1/version` | version, protocol version, features |
| `GET /v1/devices` | registered devices (management view, keyed by device code) |
| `GET /v1/signal` | WebSocket signaling: `register`, `lookup`, `ping` |
| `POST /v1/relay/alloc` | reserved for the relay transport; currently reports `available:false` |

WebSocket examples:

```json
{"type":"register","id":"K7QM4X-2W9TAN-B4H6JR","pubkey":"base64","platform":"windows","endpoints":["1.2.3.4:21118","[2408::1]:21118"],"ttl":120}
{"type":"lookup","id":"WXYZ-98-76IJKL"}
{"type":"peer","id":"WXYZ-98-76IJKL","endpoints":["5.6.7.8:21118"],"platform":"linux","online":true}
{"type":"ping"}
{"type":"pong"}
```

Registry entries expire after 180 seconds (`DEVICE_TTL`); clients should re-register on a
keepalive. The registry is in memory and intentionally stores no screen content, passwords or
private keys.

## Security / deployment notes

- This server is a **signaling directory**, not a TURN/relay yet. It never sees media.
- It is HTTP only in v1; put it behind a TLS-terminating reverse proxy (Caddy/nginx) before
  exposing it to the internet.
- There is no account system or admin authentication on the management endpoints yet; run it
  on a trusted network or add an authenticating proxy.
- The desktop client currently uses direct/LAN discovery; signaling registration from the
  client is a P1 integration. The API is stable enough to build against.

## Docker (optional, untested in this environment)

```bash
docker build -f server/Dockerfile -t meshdesk-server .
docker run --rm -p 21116:21116 meshdesk-server
```
