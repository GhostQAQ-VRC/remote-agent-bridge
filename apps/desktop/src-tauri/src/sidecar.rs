//! Lifecycle for the bundled EasyTier core process.

use crate::dto::SidecarStatusDto;
use md_core::settings::{EasyTierSettings, FrpSettings, N2nSettings};
use parking_lot::Mutex;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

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
        sanitize_log(&log_path);
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|err| format!("打开 sidecar 日志失败：{err}"))?;
        let log = Arc::new(Mutex::new(log));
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
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = match cmd.spawn() {
            Ok(child) => child,
            Err(err) => {
                let message = format!("启动 easytier-core 失败：{err}");
                *self.error.lock() = Some(message.clone());
                return Err(message);
            }
        };
        if let Some(stdout) = child.stdout.take() {
            spawn_log_reader(stdout, log.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            spawn_log_reader(stderr, log);
        }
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
        let quote = |value: String| format!("'{}'", value.replace('\'', "''"));
        let script = format!(
            "Start-Process -FilePath {} -WorkingDirectory {} -ArgumentList @('-c',{}{} ) -Verb RunAs -PassThru | Select-Object -ExpandProperty Id",
            quote(binary.display().to_string()),
            quote(working),
            quote(config.display().to_string()),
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

fn redact_line(line: &str) -> String {
    let mut out = line.to_string();
    for key in [
        "network_secret",
        "auth.token",
        "token",
        "password",
        "secret",
        "key",
    ] {
        let Some(pos) = out.find(key) else {
            continue;
        };
        let after = &out[pos + key.len()..];
        let Some(eq) = after.find('=') else {
            continue;
        };
        let rest = &after[eq + 1..];
        let Some(quote) = rest.find('"') else {
            continue;
        };
        let value_start = pos + key.len() + eq + 1 + quote;
        let Some(end) = out[value_start + 1..].find('"') else {
            continue;
        };
        out.replace_range(value_start + 1..value_start + 1 + end, "<redacted>");
    }
    out
}

fn sanitize_log(path: &Path) {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return;
    };
    let clean = raw.lines().map(redact_line).collect::<Vec<_>>().join(
        "
",
    ) + "
";
    if clean != raw {
        let _ = std::fs::write(path, clean);
    }
}

fn spawn_log_reader<R: std::io::Read + Send + 'static>(stream: R, log: Arc<Mutex<std::fs::File>>) {
    std::thread::spawn(move || {
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { break };
            let safe = redact_line(&line);
            let mut file = log.lock();
            let _ = writeln!(file, "{safe}");
        }
    });
}

#[derive(Default)]
pub struct ChildSidecar {
    process: Mutex<Option<Child>>,
    error: Mutex<Option<String>>,
    binary: Mutex<Option<PathBuf>>,
    log_path: Mutex<Option<PathBuf>>,
}

impl ChildSidecar {
    pub fn status(&self) -> SidecarStatusDto {
        let mut guard = self.process.lock();
        let mut exited = None;
        if let Some(child) = guard.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    exited = Some(format!("进程已退出（{status}）"));
                }
                Ok(None) => {}
                Err(err) => exited = Some(format!("无法读取进程状态：{err}")),
            }
        }
        if let Some(message) = exited.clone() {
            *guard = None;
            *self.error.lock() = Some(message);
        }
        SidecarStatusDto {
            running: guard.is_some(),
            pid: guard.as_ref().map(|child| child.id()),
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
    }

    pub fn start(&self, binary: &Path, args: &[String], log_path: &Path) -> Result<(), String> {
        self.stop();
        *self.error.lock() = None;
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        sanitize_log(log_path);
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
            .map_err(|err| format!("打开 sidecar 日志失败：{err}"))?;
        let log = Arc::new(Mutex::new(log));
        let mut cmd = Command::new(binary);
        cmd.args(args);
        if let Some(dir) = binary.parent() {
            cmd.current_dir(dir);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd
            .spawn()
            .map_err(|err| format!("启动 {} 失败：{err}", binary.display()))?;
        if let Some(stdout) = child.stdout.take() {
            spawn_log_reader(stdout, log.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            spawn_log_reader(stderr, log);
        }
        *self.binary.lock() = Some(binary.to_path_buf());
        *self.log_path.lock() = Some(log_path.to_path_buf());
        *self.process.lock() = Some(child);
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
            "EasyTier 无法创建 TUN 适配器：请切回“转发模式”（--no-tun，免管理员），或在 TUN 模式下点“管理员启动”安装/启动 WinTun。"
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

fn find_sidecar(dir: &str, file: &str) -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            for candidate in [
                parent.join(dir).join(file),
                parent.join("sidecars").join(dir).join(file),
            ] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
            if let Some(grand) = parent.parent() {
                let candidate = grand.join("sidecars").join(dir).join(file);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for candidate in [
            cwd.join("sidecars").join(dir).join(file),
            cwd.join(dir).join(file),
        ] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn find_frp() -> Option<PathBuf> {
    find_sidecar("frp", "frpc.exe")
}

pub fn find_n2n() -> Option<PathBuf> {
    find_sidecar("n2n", "edge.exe")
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

pub fn easytier_toml(settings: &md_core::settings::EasyTierSettings, data_dir: &Path) -> String {
    crate::easytier_config::easytier_toml(settings, data_dir)
}

fn quote_toml(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

pub fn frp_toml(settings: &FrpSettings, data_dir: &Path) -> String {
    let mut lines = vec![
        format!("serverAddr = {}", quote_toml(settings.server.trim())),
        format!("serverPort = {}", settings.server_port),
        "loginFailExit = false".into(),
        "".into(),
        format!("auth.token = {}", quote_toml(settings.token.trim())),
    ];
    if !settings.user.trim().is_empty() {
        lines.push(format!("user = {}", quote_toml(settings.user.trim())));
    }
    lines.push(String::new());
    lines.push(format!(
        "transport.protocol = {}",
        quote_toml(settings.protocol.trim())
    ));
    if settings.tls_enabled {
        lines.push("transport.tls.enable = true".into());
        if !settings.tls_server_name.trim().is_empty() {
            lines.push(format!(
                "transport.tls.serverName = {}",
                quote_toml(settings.tls_server_name.trim())
            ));
        }
        if !settings.tls_ca_file.trim().is_empty() {
            lines.push(format!(
                "transport.tls.trustedCaFile = {}",
                quote_toml(settings.tls_ca_file.trim())
            ));
        }
        if !settings.tls_cert_file.trim().is_empty() {
            lines.push(format!(
                "transport.tls.certFile = {}",
                quote_toml(settings.tls_cert_file.trim())
            ));
        }
        if !settings.tls_key_file.trim().is_empty() {
            lines.push(format!(
                "transport.tls.keyFile = {}",
                quote_toml(settings.tls_key_file.trim())
            ));
        }
    }
    lines.push(String::new());
    lines.push(format!("log.to = {}", quote_toml(settings.log_to.trim())));
    lines.push(format!(
        "log.level = {}",
        quote_toml(settings.log_level.trim())
    ));
    lines.push(format!("log.maxDays = {}", settings.log_max_days.max(1)));
    let log_dir = data_dir.join("logs");
    if settings.log_to.trim() == "file" {
        lines.push(format!(
            "log.filePath = {}",
            quote_toml(&log_dir.join("frpc.log").display().to_string())
        ));
    }
    lines.push(String::new());
    lines.push("[[proxies]]".into());
    lines.push(format!(
        "name = {}",
        quote_toml(if settings.proxy_name.trim().is_empty() {
            "meshdesk"
        } else {
            settings.proxy_name.trim()
        })
    ));
    lines.push("type = \"tcp\"".into());
    lines.push(format!(
        "localIP = {}",
        quote_toml(if settings.local_ip.trim().is_empty() {
            "127.0.0.1"
        } else {
            settings.local_ip.trim()
        })
    ));
    lines.push(format!("localPort = {}", settings.local_port));
    lines.push(format!("remotePort = {}", settings.remote_port));
    lines.push(format!(
        "transport.useEncryption = {}",
        settings.use_encryption
    ));
    lines.push(format!(
        "transport.useCompression = {}",
        settings.use_compression
    ));
    if !settings.bandwidth_limit.trim().is_empty() {
        lines.push(format!(
            "transport.bandwidthLimit = {}",
            quote_toml(settings.bandwidth_limit.trim())
        ));
    }
    if !settings.health_check_type.trim().is_empty() {
        lines.push(format!(
            "healthCheck.type = {}",
            quote_toml(settings.health_check_type.trim())
        ));
        lines.push(format!(
            "healthCheck.timeoutSeconds = {}",
            settings.health_check_timeout_seconds.max(1)
        ));
        lines.push(format!(
            "healthCheck.maxFailed = {}",
            settings.health_check_max_failed.max(1)
        ));
        lines.push(format!(
            "healthCheck.intervalSeconds = {}",
            settings.health_check_interval_seconds.max(1)
        ));
    }
    lines.join("\n") + "\n"
}

pub fn n2n_args(settings: &N2nSettings) -> Vec<String> {
    let mut args = vec!["-f".to_string()];
    if !settings.community.trim().is_empty() {
        args.push("-c".into());
        args.push(settings.community.trim().to_string());
    }
    if !settings.key.trim().is_empty() {
        args.push("-k".into());
        args.push(settings.key.trim().to_string());
    }
    if !settings.supernode.trim().is_empty() {
        args.push("-l".into());
        args.push(settings.supernode.trim().to_string());
    }
    if !settings.virtual_ip.trim().is_empty() {
        args.push("-a".into());
        args.push(settings.virtual_ip.trim().to_string());
    }
    args
}

#[cfg(test)]
mod sidecar_tests {
    use super::*;
    use md_core::settings::{FrpSettings, N2nSettings};

    #[test]
    fn frp_toml_contains_proxy_and_token() {
        let settings = FrpSettings {
            server: "frp.example.com".into(),
            token: "secret-token".into(),
            remote_port: 21119,
            ..FrpSettings::default()
        };
        let toml = frp_toml(&settings, Path::new("C:/data"));
        assert!(toml.contains("serverAddr = \"frp.example.com\""));
        assert!(toml.contains("auth.token = \"secret-token\""));
        assert!(toml.contains("remotePort = 21119"));
        assert!(toml.contains("[[proxies]]"));
    }

    #[test]
    fn n2n_args_carry_identity_and_supernode() {
        let settings = N2nSettings {
            community: "mesh".into(),
            key: "pass".into(),
            supernode: "1.2.3.4:7777".into(),
            virtual_ip: "10.127.0.2".into(),
            ..N2nSettings::default()
        };
        let args = n2n_args(&settings);
        assert!(args.windows(2).any(|pair| pair == ["-c", "mesh"]));
        assert!(args.windows(2).any(|pair| pair == ["-a", "10.127.0.2"]));
        assert!(args.windows(2).any(|pair| pair == ["-l", "1.2.3.4:7777"]));
    }

    #[test]
    fn secrets_are_redacted_from_logs() {
        let line = "network_secret = \"123456\" auth.token = \"abc\"";
        let safe = redact_line(line);
        assert!(!safe.contains("123456"));
        assert!(!safe.contains("abc"));
        assert!(safe.contains("<redacted>"));
    }
}
