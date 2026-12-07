# ADR 0003 — MCP transport and remote tool relay

- Status: accepted
- Date: 2026-12-08

## Context

MeshDesk needs to expose desktop automation to AI agents without weakening the existing
end-to-end encrypted session model. Clients differ: some speak Streamable HTTP, others only
spawn stdio MCP servers. Agents also need to choose between operating the local machine and the
remote target of an active session.

## Decision

1. Host the MCP server in the desktop process, bound to `127.0.0.1` only, with a per-install
   bearer token. Expose Streamable HTTP at `/mcp` and a minimal `/healthz`.
2. Ship `md-mcp.exe` as a stdio ↔ HTTP bridge for clients that cannot use HTTP. The bridge
   forwards JSON-RPC unchanged and supports newline and `Content-Length` framing.
3. Keep the tool executor in a separate `md-mcp` crate so the same code runs on the local
   machine and on the remote host.
4. Add `McpCall` / `McpResult` control messages to MD/1. A controller-hosted MCP server routes
   `target=remote` calls over the existing encrypted connection; the host executes them with
   its own permission policy and returns the serialized tool outcome.
5. Enforce permissions at the executing endpoint: read, file write, shell, input, screen capture
   and clipboard write are separate switches; remote AI access is opt-in on the host; view-only
   sessions reject mutating tools.
6. Restrict file tools to a canonicalized workspace and reject `..`/separator escapes. Cap
   command time and output, and shrink screenshots until the relayed payload fits the frame limit.
7. Keep an in-memory audit feed (last 50 calls) on each endpoint.

## Consequences

- AI clients get one tool surface with `target=local|remote`; no third-party relay is involved.
- The host remains the authority for remote calls; a compromised controller cannot bypass its
  permissions.
- HTTP clients and stdio-only clients are both supported without duplicating tool logic.
- Token handling is a single local secret; there is no OAuth, per-call approval, or persistent
  audit yet. These are explicit follow-ups.
- The MCP server is disabled by default and never listens on a non-loopback interface.
