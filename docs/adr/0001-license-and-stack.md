# ADR 0001 — License path, UI stack, first platform

- Status: Accepted for this implementation; license choice needs legal sign-off.
- Date: 2026-12-08
- Deciders: engineering (implementation defaults)
- Spec reference: MeshDesk 项目启动提示词 §1.1, §5, §14

## Context

The specification asks three decisions before coding:

- **A** license path: A1 AGPL derivative / A2 clean-room / A3 commercial license.
- **B** UI stack: Flutter / Tauri 2 + Web.
- **C** first platform: Windows / +Linux / all three.

No decision was explicitly confirmed by the product owner. The one hard requirement stated
was: **the frontend must be excellent and reference Claude's design language.**

The build environment has Node.js and MSVC 2022 + Windows SDK, but no Rust or Flutter SDK.
Flutter would require a multi-GB SDK and the reference Flutter remote page is AGPL.

## Decision

1. **License: A2 clean-room.** No RustDesk code, assets, message definitions or protocol
   constants were copied. Behavior was studied only from the reference source. All protocol,
   crypto, capture, input and UI code in this repository is original. Dependencies are
   permissive (MIT/Apache/BSD). The optional sidecars are bundled as separate executables
   (EasyTier LGPL-3.0, N2N GPL-3.0, FRP Apache-2.0) and are not linked into the client.
   This keeps the path open for a closed-source product, subject to legal review and the
   GPL source-distribution obligations documented in `sidecars/n2n/README.md`.
2. **UI: Tauri 2 + React 19 + TypeScript + Tailwind CSS 4**, with a custom design system
   inspired by Claude (warm ivory surfaces, terracotta accent, serif display type, hairline
   borders, restrained motion). This replaces the spec's Flutter recommendation.
3. **Platform: Windows 11 first** (DXGI capture, SendInput injection, WebView2).
   macOS/Linux capture is not implemented yet; the crate layout keeps platform code isolated.

## Consequences

Positive:

- No AGPL exposure from the client code; no dependency on the AGPL Flutter remote page.
- UI iteration speed and fidelity are much higher; the same React code runs in a browser for
  design QA (`?preview=…` mock modes) and in the Tauri shell for the real product.
- Installer is small (system WebView2 instead of bundled Chromium/Flutter engine).
- Capture/input are implemented directly against Win32/DXGI, which is the right long-term
  foundation for latency.

Negative:

- We cannot reuse `scrap`/`enigo`/RustDesk's protocol skeleton; capture and input code had to
  be written from scratch (and are less battle-tested).
- Tauri requires WebView2; H.264 decoding relies on WebCodecs support in that runtime.
- The spec's "Flutter 3.x + flutter_rust_bridge" stack is not followed; this ADR records the
  deviation deliberately.
- License A2 still needs legal confirmation before distribution; sidecar licenses (EasyTier,
  N2N GPL-3.0, FRP Apache-2.0) must be reviewed individually.

## Alternatives considered

- **Flutter**: rejected for this build (no SDK, slower UI iteration, AGPL reference page).
- **Electron**: forbidden by the spec, and would bloat the installer.
- **A1 AGPL derivative**: fastest path but forces full source disclosure; incompatible with a
  possible closed-source product. Not chosen without explicit approval.
