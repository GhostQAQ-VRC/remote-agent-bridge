//! Lifecycle for the bundled EasyTier core process.

use crate::dto::SidecarStatusDto;
use md_core::settings::EasyTierSettings;
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub struct SidecarManager {
    process: Mutex<Option<Child>>,
    error: Mutex<Option<String>>,
    binary: Mutex<Option<PathBuf>>,
    log_path: Mutex<Option<PathBuf>>,
    elevated_pid: Mutex<Option<u32>>,
}

impl Default for SidecarManager {
    fn default() -> Self {
        Self {
            process: Mutex::new(None),
            error: Mutex::new(None),
            binary: Mutex::new(None),
            log_path: Mutex::new(None),
            elevated_pid: Mutex::new(None),
        }
    }
}

impl SidecarManager {
    pub fn status(&self) -> SidecarStatusDto {
        let mut guard = self.process.lock();
        let mut exited = None;
        if let Some(child) = guard.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    exited = Some(format!(
                        "easytier-core 已退出（{}）",
                        status
                            .code()
                            .map(|code| format!("exit {code}"))
                            .unwrap_or_else(|| "terminated".into())
                    ));
                }
                Ok(None) => {}
                Err(err) => exited = Some(format!("无法读取 easytier-core 状态：{err}")),
            }
        }
        if exited.is_some() {
            *guard = None;
            if let Some(path) = self.log_path.lock().as_ref() {
                if let Some(hint) = log_hint(path) {
                    exited = Some(hint);
                }
            }
            if let Some(error) = exited.clone() {
                *self.error.lock() = Some(error);
            }
        }
        let mut elevated_pid = *self.elevated_pid.lock();
        if let Some(pid) = elevated_pid {
            if !process_alive(pid) {
                elevated_pid = None;
                *self.elevated_pid.lock() = None;
                let message =
                    "管理员 EasyTier 进程已退出；请重新诊断或再次以管理员启动".to_string();
                *self.error.lock() = Some(message.clone());
                if exited.is_none() {
                    exited = Some(message);
                }
            }
        }
        let running = guard.is_some() || elevated_pid.is_some();
        let pid = guard.as_ref().map(|child| child.id()).or(elevated_pid);
        SidecarStatusDto {
            running,
            pid,
            binary: self
                .binary
                .lock()
                .as_ref()
                .map(|path| path.display().to_string()),
            error: exited.or_else(|| self.error.lock().clone()),
        }
    }

    pub fn stop(&self) {
        let mut guard = self.process.lock();
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(pid) = self.elevated_pid.lock().take() {
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/F"])
                .output();
        }
    }

    pub fn start(&self, settings: &EasyTierSettings, data_dir: &Path) -> Result<(), String> {
        self.stop();
        *self.elevated_pid.lock() = None;
        *self.error.lock() = None;
        if !settings.enabled {
            return Ok(());
        }
        let binary = match find_core() {
            Some(path) => path,
            None => {
                let err = "未找到 easytier-core.exe。请确认 sidecars/easytier 随客户端一起安装"
                    .to_string();
                *self.error.lock() = Some(err.clone());
                return Err(err);
            }
        };
        let config = data_dir.join("sidecars").join("easytier.toml");
        if let Some(parent) = config.parent() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        std::fs::write(&config, easytier_toml(settings, data_dir))
            .map_err(|err| format!("写入 easytier.toml 失败：{err}"))?;
        let log_path = data_dir.join("logs").join("easytier.log");
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|err| format!("打开 sidecar 日志失败：{err}"))?;
        let log_err = log.try_clone().map_err(|err| err.to_string())?;
        let mut cmd = Command::new(&binary);
        cmd.arg("-c").arg(&config);
        if settings.no_tun {
            cmd.arg("--no-tun");
        }
        if settings.use_smoltcp {
            cmd.arg("--use-smoltcp");
        }
        if let Some(dir) = binary.parent() {
            cmd.current_dir(dir);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let child = match cmd.spawn() {
            Ok(child) => child,
            Err(err) => {
                let message = format!("启动 easytier-core 失败：{err}");
                *self.error.lock() = Some(message.clone());
                return Err(message);
            }
        };
        *self.binary.lock() = Some(binary);
        *self.log_path.lock() = Some(log_path);
        *self.process.lock() = Some(child);
        Ok(())
    }
    pub fn start_elevated(
        &self,
        settings: &EasyTierSettings,
        data_dir: &Path,
    ) -> Result<(), String> {
        let binary = find_core().ok_or_else(|| "未找到 easytier-core.exe".to_string())?;
        let config = data_dir.join("sidecars").join("easytier.toml");
        if let Some(parent) = config.parent() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        std::fs::write(&config, easytier_toml(settings, data_dir))
            .map_err(|err| format!("写入 easytier.toml 失败：{err}"))?;
        let working = binary
            .parent()
            .map(|dir| dir.display().to_string())
            .unwrap_or_default();
        let extra = if settings.no_tun { ", '--no-tun'" } else { "" };
        let script = format!(
            "Start-Process -FilePath '{}' -WorkingDirectory '{}' -ArgumentList @('-c','{}'{} ) -Verb RunAs -PassThru | Select-Object -ExpandProperty Id",
            binary.display(),
            working,
            config.display(),
            extra
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .map_err(|err| format!("无法启动管理员进程：{err}"))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("管理员启动被取消或失败：{}", err.trim()));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let pid = stdout
            .lines()
            .rev()
            .find_map(|line| line.trim().parse::<u32>().ok())
            .ok_or_else(|| "管理员进程已启动，但无法读取 PID".to_string())?;
        *self.elevated_pid.lock() = Some(pid);
        *self.log_path.lock() = Some(data_dir.join("logs").join("easytier.log"));
        *self.error.lock() = None;
        Ok(())
    }
}

fn process_alive(pid: u32) -> bool {
    let output = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output();
    output
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).contains(&pid.to_string()))
        .unwrap_or(false)
}

fn log_hint(path: &Path) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&data[data.len().saturating_sub(16 * 1024)..]).to_string();
    if text.contains("Failed to create adapter") || text.contains("tun device error") {
        return Some(
            "EasyTier 无法创建 TUN 适配器：可以点“管理员启动”安装/启动 WinTun，也可以切换“无 TUN 运行”（不使用虚拟 IP，适合中继/代理节点）。"
                .into(),
        );
    }
    if text.contains("拒绝访问") || text.contains("Access is denied") {
        return Some("EasyTier 权限不足：请以管理员身份运行以创建虚拟网卡/防火墙规则".into());
    }
    let line = text
        .lines()
        .rev()
        .find(|line| line.contains("ERROR"))
        .unwrap_or("");
    if !line.trim().is_empty() {
        return Some(line.trim().chars().take(240).collect());
    }
    None
}

fn find_core() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("MESHDESK_EASYTIER_PATH") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("easytier").join("easytier-core.exe"));
            candidates.push(
                dir.join("sidecars")
                    .join("easytier")
                    .join("easytier-core.exe"),
            );
            if let Some(parent) = dir.parent() {
                candidates.push(
                    parent
                        .join("sidecars")
                        .join("easytier")
                        .join("easytier-core.exe"),
                );
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(
            cwd.join("sidecars")
                .join("easytier")
                .join("easytier-core.exe"),
        );
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn peers(value: &str) -> Vec<String> {
    value
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|peer| !peer.trim().is_empty())
        .map(|peer| {
            format!(
                "\"{}\"",
                peer.trim().replace('\\', "\\\\").replace('"', "\\\"")
            )
        })
        .collect()
}

fn listeners(settings: &EasyTierSettings) -> Vec<String> {
    settings
        .listeners
        .iter()
        .filter(|listener| listener.port > 0)
        .map(|listener| {
            format!(
                "\"{}://{}:{}\"",
                listener.protocol, listener.addr, listener.port
            )
        })
        .collect()
}

pub fn easytier_toml(settings: &EasyTierSettings, data_dir: &Path) -> String {
    let peer_list = peers(&settings.peers);
    let listener_list = listeners(settings);
    let mut lines = vec![
        "instance_name = \"meshdesk\"".to_string(),
        format!("hostname = \"{}\"", settings.hostname.replace('"', "")),
        format!(
            "network_name = \"{}\"",
            settings.network_name.replace('"', "")
        ),
        format!(
            "network_secret = \"{}\"",
            settings.network_secret.replace('"', "")
        ),
        format!("ipv4 = \"{}\"", settings.virtual_ip),
        format!("peers = [{}]", peer_list.join(", ")),
        format!("listeners = [{}]", listener_list.join(", ")),
        format!("mtu = {}", settings.mtu.clamp(1000, 1500)),
        format!("latency_first = {}", settings.latency_first),
        format!("use_smoltcp = {}", settings.use_smoltcp),
        format!("disable_ipv6 = {}", settings.disable_ipv6),
        format!("auto_ipv6 = {}", settings.auto_ipv6),
        format!("enable_kcp_proxy = {}", settings.enable_kcp_proxy),
        format!("disable_kcp_input = {}", settings.disable_kcp_input),
        format!("enable_quic_proxy = {}", settings.enable_quic_proxy),
        format!("disable_quic_input = {}", settings.disable_quic_input),
        format!("disable_p2p = {}", settings.disable_p2p),
        format!("only_p2p = {}", settings.only_p2p),
        format!("latency_p2p = {}", settings.latency_p2p),
        format!(
            "use_physical_interface = {}",
            settings.use_physical_interface
        ),
        format!("enable_exit_node = {}", settings.enable_exit_node),
        format!("relay_all_peer_rpc = {}", settings.relay_all_peer_rpc),
        format!("need_p2p = {}", settings.need_p2p),
        format!("multi_thread = {}", settings.multi_thread),
        format!(
            "proxy_forward_by_system = {}",
            settings.proxy_forward_by_system
        ),
        format!("disable_encryption = {}", settings.disable_encryption),
        format!(
            "disable_tcp_hole_punching = {}",
            settings.disable_tcp_hole_punching
        ),
        format!("udp_broadcast_relay = {}", settings.udp_broadcast_relay),
        format!("disable_upnp = {}", settings.disable_upnp),
        format!(
            "disable_sym_hole_punching = {}",
            settings.disable_sym_hole_punching
        ),
        format!("enable_magic_dns = {}", settings.enable_magic_dns),
        format!("enable_private_mode = {}", settings.enable_private_mode),
        format!(
            "disable_udp_hole_punching = {}",
            settings.disable_udp_hole_punching
        ),
    ];

    if !settings.tun_name.trim().is_empty() {
        lines.push(format!("tun_name = \"{}\"", settings.tun_name.trim()));
    }
    if !settings.subnet_proxy_cidr.trim().is_empty() {
        lines.push(format!(
            "proxy_network = [\"{}\"]",
            settings.subnet_proxy_cidr.trim()
        ));
    }
    let log_dir = data_dir.join("logs");
    lines.push(format!(
        "file_logger = {{ level = \"info\", dir = \"{}\", file = \"easytier\" }}",
        log_dir.display().to_string().replace('\\', "\\\\")
    ));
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
                    lines.push(format!("proto = \"{proto}\""));
                    lines.push(format!("bind_addr = \"{bind}\""));
                    lines.push(format!("dst_addr = \"{dst}\""));
                }
            }
        }
    }
    lines.join("\n") + "\n"
}
