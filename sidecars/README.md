# Sidecar integration notes (not bundled in v1)

MeshDesk treats EasyTier, N2N and FRP as **optional external processes**. The client stores the
settings, computes deterministic virtual IPs and will use the resulting addresses as underlay
candidates, but it does **not** start or supervise these processes yet.

This keeps the license boundary clean (N2N is GPL-3.0, EasyTier has its own license, FRP is
Apache-2.0) and keeps the installer small. Ship them as separate binaries if/when the sidecar
lifecycle is implemented.

## EasyTier

Expected virtual network: `10.126.0.0/16`. The host address is derived from the device code:

```
host = 1 + (u16(BLAKE2b(normalized device code)) % 65533)
ipv4 = 10.126.(host >> 8).(host & 0xff)
```

Example configuration (the client's “复制 easytier.toml” produces this shape):

```toml
instance_name = "meshdesk"
hostname = "meshdesk-<device-code>"
network_name = "<settings.underlays.easytier.networkName>"
network_secret = "<settings.underlays.easytier.networkSecret>"
ipv4 = "10.126.x.y"
peers = ["tcp://public.easytier.top:11010"]
listeners = ["tcp://0.0.0.0:11010", "udp://0.0.0.0:11010", "wg://0.0.0.0:11011"]
mtu = 1380
tun_name = "easytier"
proxy_network = ["192.168.1.0/24"]
exit_nodes = []
relay_network_whitelist = []

latency_first = false
use_smoltcp = false
disable_ipv6 = false
auto_ipv6 = true
enable_kcp_proxy = false
disable_kcp_input = false
enable_quic_proxy = false
disable_quic_input = false
disable_p2p = false
only_p2p = false
latency_p2p = false
use_physical_interface = false
no_tun = false
enable_exit_node = false
relay_all_peer_rpc = true
need_p2p = true
multi_thread = true
proxy_forward_by_system = false
disable_encryption = false
disable_tcp_hole_punching = false
udp_broadcast_relay = false
disable_upnp = false
disable_sym_hole_punching = false
enable_magic_dns = false
enable_private_mode = false
disable_udp_hole_punching = false
```

The UI additionally exposes VPN Portal, custom routes, SOCKS5, exit-node and listener-mapping
inputs; those are emitted as `vpn_portal`, `custom_routes`, `socks5_proxy` and related keys when
enabled. Check the EasyTier version's own schema before starting it — field names are forwarded
as-is rather than validated.

Suggested lifecycle: start on toggle, restart with exponential backoff, expose status via a
local IPC/status file, stop on app exit. Never statically link EasyTier into MeshDesk.

## N2N

Expected virtual network: `10.127.0.0/16`, same derivation, MTU 1290.

```bash
edge -a 10.127.x.y -c <community> -k <key> -l <supernode:7777> -M 1290
```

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

The client UI exposes these fields (server/auth/transport/proxy/health/log) and a
“复制 frpc.toml” action that produces this configuration. The controller treats
`frps_host:remote_port` as an ordinary direct address.

## License checklist before distribution

- EasyTier — verify the repository LICENSE and keep it as a separate process.
- N2N — GPL-3.0; separate process and separate distribution channel.
- FRP — Apache-2.0; preserve NOTICE/license files.
- Do not link any of these into the MeshDesk binary.
