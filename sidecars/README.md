# Sidecar integration notes (bundled)

MeshDesk ships and supervises three optional sidecars:

| Sidecar | Binary | Version | License |
|---|---|---|---|
| EasyTier | `easytier/easytier-core.exe` | 2.6.4 | LGPL-3.0 |
| N2N | `n2n/edge.exe`, `n2n/supernode.exe` | 2.3 | GPL-3.0 |
| FRP | `frp/frpc.exe` | 0.72.0 | Apache-2.0 |

The client writes each configuration, starts the child process when its toggle is enabled,
streams and redacts its output, and stops it when the toggle is disabled or the app exits.
The single-file portable build does not contain `sidecars/`; use the `*-full.zip` asset.

## EasyTier

Expected virtual network: `10.126.0.0/16`. The host address is derived from the device code:

```
host = 1 + (u16(BLAKE2b(normalized device code)) % 65533)
ipv4 = 10.126.(host >> 8).(host & 0xff)
```

EasyTier 2.6 uses the nested TOML schema below (the client's “复制 easytier.toml” emits this
shape). Older flat keys such as `network_name`/`peers` at the top level are silently ignored
by 2.6.

```toml
instance_name = "meshdesk"
hostname = "meshdesk-<device-code>"
ipv4 = "10.126.x.y"
listeners = ["tcp://0.0.0.0:11010", "udp://0.0.0.0:11010", "wg://0.0.0.0:11011"]

[[peer]]
uri = "udp://public.easytier.top:11010"

[[peer]]
uri = "tcp://public.easytier.top:11010"

[network_identity]
network_name = "<settings.underlays.easytier.networkName>"
network_secret = "<settings.underlays.easytier.networkSecret>"

[flags]
mtu = 1380
no_tun = true
use_smoltcp = true
# ...remaining switches
```

Runtime flags are appended by MeshDesk:

```text
easytier-core -c easytier.toml --no-tun --use-smoltcp \
  --console-log-level info --file-log-level off
```

`--file-log-level off` is deliberate: EasyTier dumps the full TOML (including
`network_secret`) at info level, and its own rolling file appender would bypass MeshDesk's log
redactor. Console output is piped through the redactor into `<data>/logs/easytier.log`.

## N2N

Expected virtual network: `10.127.0.0/16`, same derivation, MTU 1290.

```bash
# The key is passed via N2N_KEY, not argv (argv is readable by other processes).
N2N_KEY=<key> edge -f -c <community> -l <supernode:7777> -a 10.127.x.y -A4
```

MeshDesk refuses to start N2N when community, supernode or key is empty. `edge.exe` would
otherwise silently connect to the public `ouno.eu.org:10084` supernode and send plaintext.
`edge.exe` has a `requireAdministrator` manifest and needs a TAP/WinTun adapter, so N2N
requires MeshDesk to run elevated.

## FRP

`frpc` maps the host's MeshDesk port (`21118` by default) to an `frps` remote port:

```toml
serverAddr = "<frps host>"
serverPort = 7000
user = "<optional user>"

auth.method = "token"
auth.token = "<settings.underlays.frp.token>"

transport.protocol = "tcp"          # tcp | kcp | quic | websocket | wss
transport.tls.enable = false
# transport.tls.serverName = "frps.example.com"
# transport.tls.trustedCaFile = "C:/certs/ca.pem"
# transport.tls.certFile = "C:/certs/client.pem"
# transport.tls.keyFile = "C:/certs/client.key"

log.level = "info"
log.maxDays = 3
log.to = "console"

[[proxies]]
name = "<settings.underlays.frp.proxyName>"
type = "tcp"
localIP = "127.0.0.1"
localPort = 21118
remotePort = 21119
transport.useEncryption = true
transport.useCompression = true
# transport.bandwidthLimit = "1MB"
healthCheck.type = "tcp"
healthCheck.timeoutSeconds = 3
healthCheck.maxFailed = 1
healthCheck.intervalSeconds = 10
```

MeshDesk pipes frpc's stdout/stderr (redacted) to `logs/frpc.console.log`. When
`log.to` includes `file`, frpc writes its own rotating file to `logs/frpc.log`; the two
writers never share a file handle.

## License checklist before distribution

- EasyTier — LGPL-3.0; keep it as a separate process and ship the license/source notice.
- N2N — GPL-3.0; a separate process alone is not enough. The exact source (including any
  Windows build patches) must accompany the binary or be offered through a written offer.
  See `n2n/README.md`.
- FRP — Apache-2.0; preserve NOTICE/license files.
- Do not link any of these into the MeshDesk binary.
