# ADR 0002 — Protocol clarifications and extensions

- Status: Accepted
- Date: 2026-12-08
- Spec reference: §6.1, §6.2, §7.4

## Context

The v1 specification is intentionally strict about the framing layout and the control
message set. A few points are underspecified or internally inconsistent when implemented.
This ADR records the smallest compatible interpretations used by MeshDesk.

## Decisions

### 1. Extended keyboard scancodes

`KeyEvent` has no `extended` field, but Windows scancodes such as Arrow keys, Insert/Delete,
right Ctrl/Alt and NumpadEnter require the `KEYEVENTF_EXTENDEDKEY` flag.

- The controller sends `mode = "scancode-ext"` for those keys (or `"scancode"` otherwise).
- The host also treats the standard E0 scancode set as extended as a fallback.
- No new proto field was added; this stays within the frozen message set.

### 2. Deterministic virtual IP from a device code

The spec claims both sides can compute `10.126.x.y` / `10.127.x.y` from the peer device code.
The code is a 12-character hash fragment of the public key and cannot be inverted to recover
the key, so the literal rule ("BLAKE2b(device_pub)") cannot be evaluated without a directory.

- MeshDesk derives the virtual host from `BLAKE2b(normalized 18-char device code)`.
- The owner computes its own virtual IP from its own code, so both values match.
- Documented in `md-core::device_code::{easytier_ip_for_code, n2n_ip_for_code}`.
- Collision handling (re-salting) is not implemented in v1.

### 3. View-only permission has no mid-session message

The control message set has no "change permission" message. Selecting "view only" in the
session toolbar therefore enforces the restriction on the controller (stop sending input) and
the host honours the permission approved at authentication time. Changing from view to control
requires a new session.

### 4. Media header dimensions

The 16-byte media header keeps `reserved = 0`. Resolution is learned by parsing the H.264 SPS
on the controller; when the SPS resolution changes (display switch), the WebCodecs decoder is
recreated. This avoids changing the frozen header layout.

### 5. Granted permission in AuthResponse

The host operator may downgrade a "control" request to "view only". The frozen AuthResponse
message has no permission field, so MeshDesk adds an optional additive field
`string permission = 5` ("control" | "view"). The controller uses it to enforce view-only
before sending StartSession. This is wire-compatible with implementations that ignore it.

### 6. Clipboard scope

Only `text/plain` up to 1 MB is synchronised. Binary clipboard formats, files and images are
out of scope for v1.

## Consequences

- Wire compatibility with a future implementation must follow these conventions; they are
  additive and do not change the framing or proto schema.
- If a directory server later exposes public keys, a second virtual-IP scheme keyed by public
  key can be added as an additional underlay without breaking this one.
