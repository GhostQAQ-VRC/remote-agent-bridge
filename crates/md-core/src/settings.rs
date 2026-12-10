use crate::error::{Error, Result};
use crate::util;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Toggle {
    pub enabled: bool,
}

impl Default for Toggle {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EasyTierListener {
    pub protocol: String,
    pub addr: String,
    pub port: u16,
}

fn default_true() -> bool {
    true
}

impl Default for EasyTierListener {
    fn default() -> Self {
        Self {
            protocol: "tcp".into(),
            addr: "0.0.0.0".into(),
            port: 11010,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EasyTierSettings {
    pub enabled: bool,
    pub network_name: String,
    pub network_secret: String,
    pub peers: String,
    pub virtual_ip: String,
    pub hostname: String,
    pub subnet_proxy_cidr: String,
    pub vpn_portal_enabled: bool,
    pub vpn_portal: String,
    pub listeners: Vec<EasyTierListener>,
    pub tun_name: String,
    pub mtu: u16,
    pub instance_recv_limit: String,
    pub network_whitelist_enabled: bool,
    pub network_whitelist: String,
    pub custom_routes_enabled: bool,
    pub custom_routes: String,
    pub socks5_enabled: bool,
    pub socks5_port: u16,
    pub socks5_username: String,
    pub socks5_password: String,
    pub exit_nodes: String,
    pub listen_mapping: String,
    pub latency_first: bool,
    pub use_smoltcp: bool,
    pub disable_ipv6: bool,
    pub auto_ipv6: bool,
    pub enable_kcp_proxy: bool,
    pub disable_kcp_input: bool,
    pub enable_quic_proxy: bool,
    pub disable_quic_input: bool,
    pub disable_p2p: bool,
    pub only_p2p: bool,
    pub latency_p2p: bool,
    pub use_physical_interface: bool,
    pub no_tun: bool,
    /// True once the user (or the 0.3.5 migration) has chosen a mode. Older
    /// settings lacked this marker and were TUN-first; migrate them to the
    /// administrator-free forwarding mode exactly once.
    #[serde(default)]
    pub tun_choice_made: bool,
    pub enable_exit_node: bool,
    pub relay_all_peer_rpc: bool,
    pub need_p2p: bool,
    pub multi_thread: bool,
    pub proxy_forward_by_system: bool,
    pub disable_encryption: bool,
    pub disable_tcp_hole_punching: bool,
    pub udp_broadcast_relay: bool,
    pub disable_upnp: bool,
    pub disable_sym_hole_punching: bool,
    pub enable_magic_dns: bool,
    pub enable_private_mode: bool,
    pub disable_udp_hole_punching: bool,
    pub port_forward: String,
    pub access_control: String,
}

impl Default for EasyTierSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            network_name: "meshdesk-home".into(),
            network_secret: String::new(),
            peers: String::new(),
            virtual_ip: String::new(),
            hostname: String::new(),
            subnet_proxy_cidr: String::new(),
            vpn_portal_enabled: false,
            vpn_portal: String::new(),
            listeners: vec![
                EasyTierListener {
                    protocol: "tcp".into(),
                    addr: "0.0.0.0".into(),
                    port: 11010,
                },
                EasyTierListener {
                    protocol: "udp".into(),
                    addr: "0.0.0.0".into(),
                    port: 11010,
                },
                EasyTierListener {
                    protocol: "wg".into(),
                    addr: "0.0.0.0".into(),
                    port: 11011,
                },
            ],
            tun_name: "et_7_jmoh".into(),
            mtu: 1380,
            instance_recv_limit: String::new(),
            network_whitelist_enabled: false,
            network_whitelist: String::new(),
            custom_routes_enabled: false,
            custom_routes: String::new(),
            socks5_enabled: false,
            socks5_port: 1080,
            socks5_username: String::new(),
            socks5_password: String::new(),
            exit_nodes: String::new(),
            listen_mapping: String::new(),
            latency_first: true,
            use_smoltcp: true,
            disable_ipv6: false,
            auto_ipv6: false,
            enable_kcp_proxy: false,
            disable_kcp_input: false,
            enable_quic_proxy: false,
            disable_quic_input: false,
            disable_p2p: false,
            only_p2p: false,
            latency_p2p: false,
            use_physical_interface: false,
            no_tun: true,
            tun_choice_made: true,
            enable_exit_node: false,
            relay_all_peer_rpc: false,
            need_p2p: false,
            multi_thread: true,
            proxy_forward_by_system: false,
            disable_encryption: false,
            disable_tcp_hole_punching: false,
            udp_broadcast_relay: false,
            disable_upnp: false,
            disable_sym_hole_punching: false,
            enable_magic_dns: true,
            enable_private_mode: false,
            disable_udp_hole_punching: false,
            port_forward: String::new(),
            access_control: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct N2nSettings {
    pub enabled: bool,
    pub community: String,
    pub key: String,
    pub supernode: String,
    pub virtual_ip: String,
}

impl Default for N2nSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            community: "meshdesk".into(),
            key: String::new(),
            supernode: String::new(),
            virtual_ip: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FrpSettings {
    pub enabled: bool,
    pub server: String,
    pub server_port: u16,
    pub remote_port: u16,
    pub token: String,
    pub user: String,
    pub protocol: String,
    pub tls_enabled: bool,
    pub tls_server_name: String,
    pub tls_ca_file: String,
    pub tls_cert_file: String,
    pub tls_key_file: String,
    pub proxy_name: String,
    pub local_ip: String,
    pub local_port: u16,
    pub use_encryption: bool,
    pub use_compression: bool,
    pub bandwidth_limit: String,
    pub health_check_type: String,
    pub health_check_timeout_seconds: u32,
    pub health_check_max_failed: u32,
    pub health_check_interval_seconds: u32,
    pub log_level: String,
    pub log_max_days: u32,
    pub log_to: String,
}

impl Default for FrpSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            server: String::new(),
            server_port: 7000,
            remote_port: 21119,
            token: String::new(),
            user: String::new(),
            protocol: "tcp".into(),
            tls_enabled: false,
            tls_server_name: String::new(),
            tls_ca_file: String::new(),
            tls_cert_file: String::new(),
            tls_key_file: String::new(),
            proxy_name: "meshdesk".into(),
            local_ip: "127.0.0.1".into(),
            local_port: 21118,
            use_encryption: true,
            use_compression: true,
            bandwidth_limit: String::new(),
            health_check_type: "tcp".into(),
            health_check_timeout_seconds: 3,
            health_check_max_failed: 1,
            health_check_interval_seconds: 10,
            log_level: "info".into(),
            log_max_days: 3,
            log_to: "console".into(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerSettings {
    pub enabled: bool,
    pub url: String,
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UnderlaySettings {
    pub lan: Toggle,
    pub ipv6: Toggle,
    pub easytier: EasyTierSettings,
    pub n2n: N2nSettings,
    pub frp: FrpSettings,
    pub server: ServerSettings,
}

impl Default for UnderlaySettings {
    fn default() -> Self {
        Self {
            lan: Toggle { enabled: true },
            ipv6: Toggle { enabled: true },
            easytier: EasyTierSettings::default(),
            n2n: N2nSettings::default(),
            frp: FrpSettings::default(),
            server: ServerSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SshProfile {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(default)]
    pub last_connected_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub device_name: String,
    pub theme: String,
    pub accent: String,
    pub ui_style: String,
    pub language: String,
    pub port: u16,
    pub lan_discovery: bool,
    pub host_enabled: bool,
    pub clipboard_default: bool,
    pub auto_reject_on_lock: bool,
    pub underlays: UnderlaySettings,
    pub quality: String,
    pub codec: String,
    pub fps_mode: String,
    pub max_fps: u32,
    pub ssh_quick_commands: Vec<String>,
    pub ssh_profiles: Vec<SshProfile>,
    pub reduce_motion: bool,
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    // MCP / AI access
    pub mcp_enabled: bool,
    pub mcp_port: u16,
    pub mcp_token: String,
    pub mcp_allow_remote: bool,
    pub mcp_allow_read: bool,
    pub mcp_allow_write: bool,
    pub mcp_allow_shell: bool,
    pub mcp_allow_input: bool,
    pub mcp_allow_screen: bool,
    pub mcp_allow_clipboard_write: bool,
    pub mcp_workspace: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            device_name: util::default_device_name(),
            theme: "light".into(),
            accent: "clay".into(),
            ui_style: "claude".into(),
            language: "zh".into(),
            port: 21118,
            lan_discovery: true,
            host_enabled: false,
            clipboard_default: true,
            auto_reject_on_lock: true,
            underlays: UnderlaySettings::default(),
            quality: "balanced".into(),
            codec: "auto".into(),
            fps_mode: "fixed".into(),
            max_fps: 60,
            ssh_quick_commands: vec![
                "ls -la".into(),
                "pwd".into(),
                "df -h".into(),
                "uname -a".into(),
                "top".into(),
            ],
            ssh_profiles: Vec::new(),
            reduce_motion: false,
            start_with_windows: false,
            minimize_to_tray: true,
            mcp_enabled: false,
            mcp_port: 21119,
            mcp_token: String::new(),
            mcp_allow_remote: false,
            mcp_allow_read: true,
            mcp_allow_write: false,
            mcp_allow_shell: false,
            mcp_allow_input: false,
            mcp_allow_screen: true,
            mcp_allow_clipboard_write: false,
            mcp_workspace: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRecord {
    pub code: String,
    pub name: String,
    pub platform: String,
    pub trusted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online: Option<bool>,
    pub last_seen_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_route: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_addr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rtt_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorite: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentEntry {
    pub id: String,
    pub code: Option<String>,
    pub name: String,
    pub platform: String,
    pub route: String,
    pub addr: Option<String>,
    pub at: u64,
    pub duration_ms: u64,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustedDevice {
    pub code: String,
    pub name: String,
    pub platform: String,
    pub trusted_at: u64,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Persisted {
    pub first_run: bool,
    pub settings: Settings,
    pub password_hash: Option<String>,
    pub devices: Vec<DeviceRecord>,
    pub history: Vec<RecentEntry>,
    pub trusted: Vec<TrustedDevice>,
}

impl Default for Persisted {
    fn default() -> Self {
        Self {
            first_run: true,
            settings: Settings::default(),
            password_hash: None,
            devices: Vec::new(),
            history: Vec::new(),
            trusted: Vec::new(),
        }
    }
}

pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MeshDesk")
}

fn state_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}

impl Persisted {
    pub fn load(dir: &Path) -> Self {
        let path = state_path(dir);
        let backup = dir.join("state.json.bak");
        let raw = match std::fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Self::load_backup(&path, &backup).unwrap_or_default();
            }
            Err(err) => {
                tracing::warn!(%err, "state.json read failed; trying backup");
                return Self::load_backup(&path, &backup).unwrap_or_default();
            }
        };
        match Self::parse(&raw) {
            Some(state) => state,
            None => {
                tracing::warn!("state.json is corrupt; trying backup");
                if let Some(state) = Self::load_backup(&path, &backup) {
                    return state;
                }
                let _ = std::fs::rename(&path, dir.join("state.corrupt.json"));
                Persisted::default()
            }
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        match serde_json::from_str::<Persisted>(raw) {
            Ok(mut state) => {
                if !state.settings.underlays.easytier.tun_choice_made {
                    // 0.3.6 switches the default to forwarding (no TUN,
                    // no administrator prompt). Existing settings get
                    // migrated once; the explicit TUN choice remains
                    // available and is persisted afterwards.
                    state.settings.underlays.easytier.no_tun = true;
                    state.settings.underlays.easytier.tun_choice_made = true;
                }
                Some(state)
            }
            Err(err) => {
                tracing::warn!(%err, "state.json is corrupt");
                None
            }
        }
    }

    fn load_backup(path: &Path, backup: &Path) -> Option<Self> {
        let raw = std::fs::read_to_string(backup).ok()?;
        let state = Self::parse(&raw)?;
        // Restore the good copy so the next save does not copy the corrupt
        // file over the backup.
        let _ = std::fs::copy(backup, path);
        Some(state)
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        let path = state_path(dir);
        let tmp = dir.join("state.json.tmp");
        let json = serde_json::to_vec_pretty(self)
            .map_err(|e| Error::Config(format!("serialize state: {e}")))?;
        std::fs::write(&tmp, json)?;
        // Keep one previous generation; the Windows remove+rename below is not
        // atomic, so a crash in the window can fall back to the backup.
        let _ = std::fs::copy(&path, dir.join("state.json.bak"));
        let _ = std::fs::remove_file(&path);
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }
}

pub fn history_push(history: &mut Vec<RecentEntry>, entry: RecentEntry) {
    history.insert(0, entry);
    history.truncate(200);
}

pub fn upsert_device(devices: &mut Vec<DeviceRecord>, record: DeviceRecord) {
    if let Some(existing) = devices.iter_mut().find(|d| d.code == record.code) {
        existing.name = record.name;
        existing.platform = record.platform;
        existing.last_seen_at = record.last_seen_at;
        existing.last_route = record.last_route.clone().or(existing.last_route.clone());
        existing.last_addr = record.last_addr.clone().or(existing.last_addr.clone());
        existing.rtt_ms = record.rtt_ms.or(existing.rtt_ms);
        existing.trusted = existing.trusted || record.trusted;
    } else {
        devices.push(record);
    }
    devices.sort_by_key(|device| std::cmp::Reverse(device.last_seen_at));
}

#[cfg(test)]
mod forwarding_default_tests {
    use super::*;

    #[test]
    fn easy_tier_defaults_to_forwarding() {
        let settings = EasyTierSettings::default();
        assert!(
            settings.no_tun,
            "EasyTier should default to forwarding mode"
        );
        assert!(settings.tun_choice_made);
    }

    #[test]
    fn window_defaults_are_tray_on_autostart_off() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(settings.minimize_to_tray);
        assert!(!settings.start_with_windows);
        assert!(settings.ssh_profiles.is_empty());
    }

    #[test]
    fn partial_ssh_profile_does_not_corrupt_state() {
        let json = r#"{"settings":{"sshProfiles":[{"host":"example.com","username":"root"}]}}"#;
        let state: Persisted = serde_json::from_str(json).unwrap();
        assert_eq!(state.settings.ssh_profiles.len(), 1);
        assert_eq!(state.settings.ssh_profiles[0].host, "example.com");
        assert_eq!(state.settings.ssh_profiles[0].port, 0);
    }

    #[test]
    fn corrupt_state_recovers_from_backup() {
        let dir = std::env::temp_dir().join(format!(
            "meshdesk-settings-backup-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut good = Persisted::default();
        good.settings.device_name = "BackupDevice".into();
        std::fs::write(
            dir.join("state.json.bak"),
            serde_json::to_vec(&good).unwrap(),
        )
        .unwrap();
        std::fs::write(dir.join("state.json"), b"{not json").unwrap();
        let loaded = Persisted::load(&dir);
        assert_eq!(loaded.settings.device_name, "BackupDevice");
        // The backup is restored so the next save cannot copy the corrupt file
        // over it again.
        let restored = std::fs::read_to_string(dir.join("state.json")).unwrap();
        assert!(serde_json::from_str::<Persisted>(&restored).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_state_migrates_once_to_forwarding() {
        let dir = std::env::temp_dir().join(format!(
            "meshdesk-settings-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut state = Persisted::default();
        state.settings.underlays.easytier.no_tun = false;
        state.settings.underlays.easytier.tun_choice_made = false;
        std::fs::write(dir.join("state.json"), serde_json::to_vec(&state).unwrap()).unwrap();
        let loaded = Persisted::load(&dir);
        assert!(loaded.settings.underlays.easytier.no_tun);
        assert!(loaded.settings.underlays.easytier.tun_choice_made);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
