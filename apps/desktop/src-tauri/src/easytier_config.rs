//! EasyTier 2.6.x TOML writer.
//!
//! The 2.6 schema nests network identity under `[network_identity]`, peers
//! under `[[peer]] uri`, and most runtime switches under `[flags]`. Older
//! MeshDesk builds wrote these as top-level keys, which EasyTier 2.6 silently
//! ignored — leaving the node on the default network and with no peers.

use md_core::settings::EasyTierSettings;
use std::path::Path;

fn quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

/// Expand each TCP/UDP peer with its sibling transport. UDP 11010 is commonly
/// filtered while the same relay also accepts TCP; the core keeps whichever
/// connection succeeds. TCP-only relays similarly get a UDP attempt.
fn peers(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in value
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(str::trim)
        .filter(|peer| !peer.is_empty())
    {
        let uri = if raw.contains("://") {
            raw.to_string()
        } else {
            format!("tcp://{raw}")
        };
        if !out.iter().any(|existing| existing == &uri) {
            out.push(uri.clone());
        }
        if let Some(rest) = uri.strip_prefix("udp://") {
            let tcp = format!("tcp://{rest}");
            if !out.iter().any(|existing| existing == &tcp) {
                out.push(tcp);
            }
        } else if let Some(rest) = uri.strip_prefix("tcp://") {
            let udp = format!("udp://{rest}");
            if !out.iter().any(|existing| existing == &udp) {
                out.push(udp);
            }
        }
    }
    out
}

fn listeners(settings: &EasyTierSettings) -> Vec<String> {
    settings
        .listeners
        .iter()
        .filter(|listener| listener.port > 0)
        .map(|listener| {
            quote(&format!(
                "{}://{}:{}",
                listener.protocol, listener.addr, listener.port
            ))
        })
        .collect()
}

fn split_values(value: &str) -> Vec<String> {
    value
        .split(|c: char| c == ',' || c == ';' || c == '\n' || c.is_whitespace())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .collect()
}

fn parse_bps(value: &str) -> Option<u64> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let lower = value.to_ascii_lowercase();
    let (number, factor) = if let Some(rest) = lower.strip_suffix("gb") {
        (rest, 1024u64 * 1024 * 1024)
    } else if let Some(rest) = lower.strip_suffix("mb") {
        (rest, 1024u64 * 1024)
    } else if let Some(rest) = lower.strip_suffix("kb") {
        (rest, 1024u64)
    } else if let Some(rest) = lower.strip_suffix('b') {
        (rest, 1u64)
    } else {
        (lower.as_str(), 1u64)
    };
    number
        .trim()
        .parse::<u64>()
        .ok()
        .and_then(|n| n.checked_mul(factor))
}

pub fn easytier_toml(settings: &EasyTierSettings, _data_dir: &Path) -> String {
    let mut lines = vec![
        "instance_name = \"meshdesk\"".to_string(),
        format!("listeners = [{}]", listeners(settings).join(", ")),
    ];
    if !settings.hostname.trim().is_empty() {
        lines.push(format!("hostname = {}", quote(settings.hostname.trim())));
    }
    if !settings.virtual_ip.trim().is_empty() {
        lines.push(format!("ipv4 = {}", quote(settings.virtual_ip.trim())));
    }

    let exit_nodes = split_values(&settings.exit_nodes);
    if !exit_nodes.is_empty() {
        lines.push(format!(
            "exit_nodes = [{}]",
            exit_nodes
                .iter()
                .map(|node| quote(node))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let routes = if settings.custom_routes_enabled {
        split_values(&settings.custom_routes)
    } else {
        Vec::new()
    };
    if !routes.is_empty() {
        lines.push(format!(
            "routes = [{}]",
            routes
                .iter()
                .map(|route| quote(route))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let mapped = split_values(&settings.listen_mapping);
    if !mapped.is_empty() {
        lines.push(format!(
            "mapped_listeners = [{}]",
            mapped
                .iter()
                .map(|listener| quote(listener))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if settings.socks5_enabled {
        let auth = if settings.socks5_username.trim().is_empty() {
            String::new()
        } else {
            format!(
                "{}:{}@",
                settings.socks5_username.trim(),
                settings.socks5_password.trim()
            )
        };
        lines.push(format!(
            "socks5_proxy = {}",
            quote(&format!("socks5://{auth}0.0.0.0:{}", settings.socks5_port))
        ));
    }
    // Logging is configured through CLI flags in `SidecarManager::start`.
    // EasyTier 2.6 has no `file_logger` TOML key (it silently ignores it), and
    // its own rolling appender would bypass MeshDesk's log redactor.

    for peer in peers(&settings.peers) {
        lines.push(String::new());
        lines.push("[[peer]]".into());
        lines.push(format!("uri = {}", quote(&peer)));
    }

    for cidr in split_values(&settings.subnet_proxy_cidr) {
        let (cidr, mapped) = cidr
            .split_once("->")
            .map(|(a, b)| (a.trim(), Some(b.trim())))
            .unwrap_or((cidr.as_str(), None));
        lines.push(String::new());
        lines.push("[[proxy_network]]".into());
        lines.push(format!("cidr = {}", quote(cidr)));
        if let Some(mapped) = mapped {
            lines.push(format!("mapped_cidr = {}", quote(mapped)));
        }
        lines.push("allow = [\"tcp\", \"udp\", \"icmp\"]".into());
    }

    lines.push(String::new());
    lines.push("[network_identity]".into());
    lines.push(format!("network_name = {}", quote(&settings.network_name)));
    lines.push(format!(
        "network_secret = {}",
        quote(&settings.network_secret)
    ));

    lines.push(String::new());
    lines.push("[flags]".into());
    lines.push(format!("mtu = {}", settings.mtu.clamp(1000, 9000)));
    lines.push(format!("no_tun = {}", settings.no_tun));
    lines.push(format!("use_smoltcp = {}", settings.use_smoltcp));
    lines.push(format!("latency_first = {}", settings.latency_first));
    lines.push(format!("disable_p2p = {}", settings.disable_p2p));
    lines.push(format!("p2p_only = {}", settings.only_p2p));
    lines.push(format!("lazy_p2p = {}", settings.latency_p2p));
    lines.push(format!("bind_device = {}", settings.use_physical_interface));
    lines.push(format!("enable_exit_node = {}", settings.enable_exit_node));
    lines.push(format!(
        "relay_all_peer_rpc = {}",
        settings.relay_all_peer_rpc
    ));
    lines.push(format!("need_p2p = {}", settings.need_p2p));
    lines.push(format!("multi_thread = {}", settings.multi_thread));
    lines.push(format!(
        "proxy_forward_by_system = {}",
        settings.proxy_forward_by_system
    ));
    lines.push(format!(
        "enable_encryption = {}",
        !settings.disable_encryption
    ));
    lines.push(format!(
        "disable_tcp_hole_punching = {}",
        settings.disable_tcp_hole_punching
    ));
    lines.push(format!(
        "enable_udp_broadcast_relay = {}",
        settings.udp_broadcast_relay
    ));
    lines.push(format!("disable_upnp = {}", settings.disable_upnp));
    lines.push(format!(
        "disable_sym_hole_punching = {}",
        settings.disable_sym_hole_punching
    ));
    lines.push(format!("accept_dns = {}", settings.enable_magic_dns));
    lines.push(format!("private_mode = {}", settings.enable_private_mode));
    lines.push(format!(
        "disable_udp_hole_punching = {}",
        settings.disable_udp_hole_punching
    ));
    lines.push(format!("enable_ipv6 = {}", !settings.disable_ipv6));
    lines.push(format!("enable_kcp_proxy = {}", settings.enable_kcp_proxy));
    lines.push(format!(
        "disable_kcp_input = {}",
        settings.disable_kcp_input
    ));
    lines.push(format!(
        "enable_quic_proxy = {}",
        settings.enable_quic_proxy
    ));
    lines.push(format!(
        "disable_quic_input = {}",
        settings.disable_quic_input
    ));
    if !settings.tun_name.trim().is_empty() {
        lines.push(format!("dev_name = {}", quote(settings.tun_name.trim())));
    }
    if let Some(limit) = parse_bps(&settings.instance_recv_limit) {
        lines.push(format!("instance_recv_bps_limit = {limit}"));
    }
    if settings.network_whitelist_enabled {
        let list = split_values(&settings.network_whitelist);
        let value = if list.is_empty() {
            "*".to_string()
        } else {
            list.join(" ")
        };
        lines.push(format!("relay_network_whitelist = {}", quote(&value)));
    }

    for rule in settings
        .port_forward
        .split(['\n', ';'])
        .map(str::trim)
        .filter(|rule| !rule.is_empty())
    {
        if let Some((proto, rest)) = rule.split_once("://") {
            if let Some((bind, dst)) = rest.split_once('/') {
                if matches!(proto, "tcp" | "udp") {
                    lines.push(String::new());
                    lines.push("[[port_forward]]".into());
                    lines.push(format!("proto = {proto:?}"));
                    lines.push(format!("bind_addr = {}", quote(bind)));
                    lines.push(format!("dst_addr = {}", quote(dst)));
                }
            }
        }
    }
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> EasyTierSettings {
        EasyTierSettings {
            network_name: "meshdesk-home".into(),
            network_secret: "secret".into(),
            virtual_ip: "10.126.1.2".into(),
            peers: "udp://relay.example.com:11010".into(),
            port_forward: "tcp://127.0.0.1:21118/10.126.1.3:21118".into(),
            ..EasyTierSettings::default()
        }
    }

    #[test]
    fn writes_easytier_2_6_schema() {
        let toml = easytier_toml(&settings(), Path::new("C:\\data"));
        assert!(toml.contains("[network_identity]"));
        assert!(toml.contains("network_name = \"meshdesk-home\""));
        assert!(toml.contains("[[peer]]"));
        assert!(toml.contains("uri = \"udp://relay.example.com:11010\""));
        assert!(toml.contains("uri = \"tcp://relay.example.com:11010\""));
        assert!(toml.contains("[flags]"));
        assert!(toml.contains("no_tun = true"));
        assert!(toml.contains("[[port_forward]]"));
        assert!(toml.contains("bind_addr = \"127.0.0.1:21118\""));
        // EasyTier 2.6 has no file_logger key; logging is configured via CLI.
        assert!(!toml.contains("file_logger"));
    }
}
