use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;
use tokio_util::sync::CancellationToken;

pub const DISCOVERY_PORT: u16 = 21118;
const PEER_TTL: Duration = Duration::from_secs(15);
const BROADCAST_INTERVAL: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WirePacket {
    md: u8,
    kind: String,
    code: String,
    name: String,
    platform: String,
    port: u16,
    ts: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanPeer {
    pub code: String,
    pub name: String,
    pub platform: String,
    pub addr: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rtt_ms: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct LocalPeer {
    pub code: String,
    pub name: String,
    pub platform: String,
    /// TCP listening port; 0 means "not accepting connections".
    pub port: u16,
}

struct PeerEntry {
    peer: LanPeer,
    seen: Instant,
}

pub struct DiscoveryHandle {
    peers: Arc<Mutex<HashMap<String, PeerEntry>>>,
    local: Arc<Mutex<LocalPeer>>,
    cancel: CancellationToken,
}

impl DiscoveryHandle {
    pub fn start(local: LocalPeer) -> Self {
        let peers = Arc::new(Mutex::new(HashMap::new()));
        let local = Arc::new(Mutex::new(local));
        let cancel = CancellationToken::new();
        tokio::spawn(run_prober(local.clone(), peers.clone(), cancel.clone()));
        tokio::spawn(run_responder(local.clone(), peers.clone(), cancel.clone()));
        Self {
            peers,
            local,
            cancel,
        }
    }

    pub fn set_local(&self, peer: LocalPeer) {
        *self.local.lock() = peer;
    }

    pub fn peers(&self) -> Vec<LanPeer> {
        let now = Instant::now();
        let mut list: Vec<LanPeer> = self
            .peers
            .lock()
            .values()
            .filter(|entry| now.duration_since(entry.seen) < PEER_TTL)
            .map(|entry| entry.peer.clone())
            .collect();
        list.sort_by_key(|peer| peer.name.to_lowercase());
        list
    }

    pub fn stop(&self) {
        self.cancel.cancel();
    }
}

fn make_packet(kind: &str, local: &LocalPeer) -> WirePacket {
    WirePacket {
        md: 1,
        kind: kind.to_string(),
        code: local.code.clone(),
        name: local.name.clone(),
        platform: local.platform.clone(),
        port: local.port,
        ts: md_core::util::now_ms(),
    }
}

fn parse(bytes: &[u8]) -> Option<WirePacket> {
    if bytes.len() > 2048 {
        return None;
    }
    let packet: WirePacket = serde_json::from_slice(bytes).ok()?;
    if packet.md != 1 || packet.code.is_empty() {
        return None;
    }
    Some(packet)
}

fn record(
    peers: &Mutex<HashMap<String, PeerEntry>>,
    packet: &WirePacket,
    src: SocketAddr,
    rtt: Option<u32>,
) {
    if packet.port == 0 && packet.kind == "ping" {
        // Controllers advertise port 0; they are not connectable devices.
        return;
    }
    let host = match src.ip() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => format!("[{v6}]"),
    };
    let addr = format!("{host}:{}", packet.port);
    let mut map = peers.lock();
    let entry = map.entry(packet.code.clone()).or_insert_with(|| PeerEntry {
        peer: LanPeer {
            code: packet.code.clone(),
            name: packet.name.clone(),
            platform: packet.platform.clone(),
            addr: addr.clone(),
            rtt_ms: rtt,
        },
        seen: Instant::now(),
    });
    entry.peer.name = packet.name.clone();
    entry.peer.platform = packet.platform.clone();
    entry.peer.addr = addr;
    if let Some(rtt) = rtt {
        entry.peer.rtt_ms = Some(rtt);
    }
    entry.seen = Instant::now();
}

fn sweep(peers: &Mutex<HashMap<String, PeerEntry>>) {
    let now = Instant::now();
    peers
        .lock()
        .retain(|_, entry| now.duration_since(entry.seen) < PEER_TTL);
}

async fn run_prober(
    local: Arc<Mutex<LocalPeer>>,
    peers: Arc<Mutex<HashMap<String, PeerEntry>>>,
    cancel: CancellationToken,
) {
    let socket = match UdpSocket::bind("0.0.0.0:0").await {
        Ok(socket) => socket,
        Err(err) => {
            tracing::warn!(%err, "lan discovery: could not bind prober socket");
            return;
        }
    };
    let _ = socket.set_broadcast(true);
    let mut buf = [0u8; 2048];
    let mut ticker = tokio::time::interval(BROADCAST_INTERVAL);
    let mut last_ping = Instant::now();
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            _ = ticker.tick() => {
                let packet = make_packet("ping", &local.lock().clone());
                if let Ok(bytes) = serde_json::to_vec(&packet) {
                    last_ping = Instant::now();
                    for target in broadcast_targets(DISCOVERY_PORT) {
                        let _ = socket.send_to(&bytes, target).await;
                    }
                }
                sweep(&peers);
            }
            received = socket.recv_from(&mut buf) => {
                if let Ok((len, src)) = received {
                    if let Some(packet) = parse(&buf[..len]) {
                        if packet.code == local.lock().code {
                            continue;
                        }
                        let rtt = if packet.kind == "pong" {
                            Some(last_ping.elapsed().as_millis().min(999) as u32)
                        } else {
                            None
                        };
                        record(&peers, &packet, src, rtt);
                    }
                }
            }
        }
    }
}

async fn run_responder(
    local: Arc<Mutex<LocalPeer>>,
    peers: Arc<Mutex<HashMap<String, PeerEntry>>>,
    cancel: CancellationToken,
) {
    let socket = match UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)).await {
        Ok(socket) => socket,
        Err(err) => {
            tracing::debug!(%err, "lan discovery: responder port unavailable (another instance?)");
            return;
        }
    };
    let mut buf = [0u8; 2048];
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            received = socket.recv_from(&mut buf) => {
                if let Ok((len, src)) = received {
                    if let Some(packet) = parse(&buf[..len]) {
                        let me = local.lock().clone();
                        if packet.code == me.code {
                            continue;
                        }
                        if packet.kind == "ping" && me.port != 0 {
                            record(&peers, &packet, src, None);
                            let pong = make_packet("pong", &me);
                            if let Ok(bytes) = serde_json::to_vec(&pong) {
                                let _ = socket.send_to(&bytes, src).await;
                            }
                        } else if packet.kind == "pong" {
                            record(&peers, &packet, src, None);
                        }
                    }
                }
            }
        }
    }
}

fn broadcast_targets(port: u16) -> Vec<SocketAddr> {
    let mut targets: Vec<SocketAddr> = vec![
        SocketAddr::from(([127, 0, 0, 1], port)),
        SocketAddr::from(([255, 255, 255, 255], port)),
    ];
    if let Ok(interfaces) = if_addrs::get_if_addrs() {
        for interface in interfaces {
            if let if_addrs::IfAddr::V4(ifv4) = interface.addr {
                if ifv4.ip.is_loopback() {
                    continue;
                }
                let broadcast = Ipv4Addr::from(u32::from(ifv4.ip) | !u32::from(ifv4.netmask));
                if broadcast != Ipv4Addr::UNSPECIFIED && broadcast != Ipv4Addr::BROADCAST {
                    targets.push(SocketAddr::V4(SocketAddrV4::new(broadcast, port)));
                }
            }
        }
    }
    targets.sort_by_key(|addr| addr.to_string());
    targets.dedup();
    targets
}

/// Local IPv4 addresses suitable for sharing (excludes loopback/link-local).
pub fn local_ipv4_addresses() -> Vec<String> {
    let mut addresses: Vec<String> = Vec::new();
    if let Ok(interfaces) = if_addrs::get_if_addrs() {
        for interface in interfaces {
            if let if_addrs::IfAddr::V4(ifv4) = interface.addr {
                if ifv4.ip.is_loopback() || ifv4.ip.is_link_local() {
                    continue;
                }
                let address = ifv4.ip.to_string();
                if !addresses.contains(&address) {
                    addresses.push(address);
                }
            }
        }
    }
    addresses
}
