//! Lifecycle for the bundled EasyTier core process.

use crate::dto::SidecarStatusDto;
use md_core::settings::{EasyTierSettings, FrpSettings, N2nSettings};
use parking_lot::Mutex;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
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
            *self.binary.lock() = None;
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
        // EasyTier dumps the whole TOML (including network_secret) at info
        // level. Keep console output (it goes through `redact_line`), but turn
        // off EasyTier's own rolling file appender: that file bypasses the
        // redactor entirely.
        cmd.arg("--console-log-level").arg("info");
        cmd.arg("--file-log-level").arg("off");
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
        self.stop();
        *self.error.lock() = None;
        let binary = find_core().ok_or_else(|| "未找到 easytier-core.exe".to_string())?;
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
        let working = binary
            .parent()
            .map(|dir| dir.display().to_string())
            .unwrap_or_default();
        let mut extra = String::new();
        if settings.no_tun {
            extra.push_str(", '--no-tun'");
        }
        if settings.use_smoltcp {
            extra.push_str(", '--use-smoltcp'");
        }
        extra.push_str(", '--console-log-level', 'info', '--file-log-level', 'off'");
        let quote = |value: String| format!("'{}'", value.replace('\'', "''"));
        // Start-Process joins -ArgumentList elements with spaces; a path with
        // spaces must carry literal double quotes into the final command line.
        let quote_arg = |value: String| format!("'\"{}\"'", value.replace('\'', "''"));
        let script = format!(
            "Start-Process -FilePath {} -WorkingDirectory {} -ArgumentList @('-c',{}{} ) -Verb RunAs -PassThru | Select-Object -ExpandProperty Id",
            quote(binary.display().to_string()),
            quote(working),
            quote_arg(config.display().to_string()),
            extra
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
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

/// Longest keys first so `network_secret` wins over `secret` and
/// `auth.token` wins over `token` at the same position.
const SECRET_KEYS: &[&str] = &[
    "network_secret",
    "network-secret",
    "networksecret",
    "access_token",
    "access-token",
    "private_key",
    "private-key",
    "socks5_proxy",
    "socks5-proxy",
    "encrypt_key",
    "encrypt-key",
    "auth.token",
    "auth-token",
    "community",
    "password",
    "apikey",
    "api_key",
    "api-key",
    "passwd",
    "secret",
    "token",
    "key",
];

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// If a secret key starts at `index`, return its end offset and the offset of
/// the `=`/`:` separator that follows it.
fn secret_key_at(lower: &str, index: usize) -> Option<(usize, usize)> {
    for key in SECRET_KEYS {
        let end = index + key.len();
        if end > lower.len()
            || !lower.is_char_boundary(index)
            || !lower.is_char_boundary(end)
            || &lower[index..end] != *key
        {
            continue;
        }
        let bytes = lower.as_bytes();
        if index > 0 && is_word_byte(bytes[index - 1]) {
            continue;
        }
        if end < bytes.len() && is_word_byte(bytes[end]) {
            continue;
        }
        let mut cursor = end;
        while cursor < bytes.len() && (bytes[cursor] == b' ' || bytes[cursor] == b'\t') {
            cursor += 1;
        }
        if cursor >= bytes.len() {
            continue;
        }
        if bytes[cursor] == b'=' || bytes[cursor] == b':' {
            return Some((end, cursor));
        }
    }
    None
}

/// Return the value byte range (without quotes) starting at `start`.
fn value_range(line: &str, start: usize) -> Option<(usize, usize)> {
    let bytes = line.as_bytes();
    if start >= bytes.len() {
        return None;
    }
    match bytes[start] {
        b'"' => {
            let mut cursor = start + 1;
            while cursor < bytes.len() {
                match bytes[cursor] {
                    b'\\' => cursor += 2,
                    b'"' => return Some((start + 1, cursor)),
                    _ => cursor += 1,
                }
            }
            None
        }
        b'\'' => {
            let mut cursor = start + 1;
            while cursor < bytes.len() {
                if bytes[cursor] == b'\'' {
                    return Some((start + 1, cursor));
                }
                cursor += 1;
            }
            None
        }
        _ => {
            let mut cursor = start;
            while cursor < bytes.len() {
                let byte = bytes[cursor];
                if byte.is_ascii_whitespace()
                    || matches!(byte, b',' | b';' | b'}' | b']' | b')' | b'"' | b'\'')
                {
                    break;
                }
                cursor += 1;
            }
            (cursor > start).then_some((start, cursor))
        }
    }
}

/// Redact credentials embedded in a URL (`socks5://user:pass@host`), otherwise
/// replace the whole value.
fn redact_value(value: &str) -> String {
    if let Some(scheme) = value.find("://") {
        let after = &value[scheme + 3..];
        if let Some(at) = after.rfind('@') {
            if at > 0 {
                return format!("{}<redacted>{}", &value[..scheme + 3], &after[at..]);
            }
        }
    }
    "<redacted>".to_string()
}

impl Drop for SidecarManager {
    fn drop(&mut self) {
        if let Some(mut child) = self.process.lock().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(pid) = self.elevated_pid.lock().take() {
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/F"])
                .output();
        }
    }
}

/// Redact secrets in one log line. Handles case-insensitive keys, `=`/`:`
/// separators, double/single/bare values, URL userinfo and repeated
/// occurrences. Key matching uses identifier boundaries, so `monkey`,
/// `keyframe` and `public_key` are left alone.
fn redact_line(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let mut out = String::with_capacity(line.len());
    let mut index = 0;
    while index < line.len() {
        if let Some((_, separator)) = secret_key_at(&lower, index) {
            let mut value_start = separator + 1;
            while value_start < line.len()
                && (line.as_bytes()[value_start] == b' ' || line.as_bytes()[value_start] == b'\t')
            {
                value_start += 1;
            }
            if let Some((start, end)) = value_range(line, value_start) {
                out.push_str(&line[index..start]);
                out.push_str(&redact_value(&line[start..end]));
                index = end;
                continue;
            }
        }
        let ch = line[index..].chars().next().unwrap();
        out.push(ch);
        index += ch.len_utf8();
    }
    out
}

/// Rewrite an existing log through the redactor without loading it fully into
/// memory. The file is only replaced when a redaction (or lossy UTF-8 repair)
/// actually changed something.
pub(crate) fn sanitize_log(path: &Path) {
    let Ok(file) = std::fs::File::open(path) else {
        return;
    };
    let mut reader = BufReader::new(file);
    let tmp = path.with_extension("redact.tmp");
    let Ok(mut writer) = std::fs::File::create(&tmp) else {
        return;
    };
    let mut buffer = Vec::new();
    let mut changed = false;
    loop {
        buffer.clear();
        match reader.read_until(b'\n', &mut buffer) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => {
                let _ = std::fs::remove_file(&tmp);
                return;
            }
        }
        let text = String::from_utf8_lossy(&buffer);
        let safe = redact_line(&text);
        if safe.as_str() != text.as_ref() {
            changed = true;
        }
        if writer.write_all(safe.as_bytes()).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return;
        }
    }
    drop(writer);
    drop(reader);
    if changed {
        let _ = std::fs::remove_file(path);
        if let Err(err) = std::fs::rename(&tmp, path) {
            tracing::warn!(%err, path = %path.display(), "failed to replace sanitized log");
        }
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

fn spawn_log_reader<R: std::io::Read + Send + 'static>(stream: R, log: Arc<Mutex<std::fs::File>>) {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut buffer = Vec::new();
        loop {
            buffer.clear();
            match reader.read_until(b'\n', &mut buffer) {
                Ok(0) => break,
                // A single non-UTF-8 line must not stop the reader: decode it
                // lossily and keep streaming.
                Ok(_) => {
                    let text = String::from_utf8_lossy(&buffer);
                    let safe = redact_line(&text);
                    let mut file = log.lock();
                    let _ = file.write_all(safe.as_bytes());
                }
                Err(_) => break,
            }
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
            *self.binary.lock() = None;
            if let Some(path) = self.log_path.lock().as_ref() {
                if let Some(hint) = log_hint(path) {
                    exited = Some(hint);
                }
            }
            *self.error.lock() = Some(exited.clone().unwrap_or(message));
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
        *self.binary.lock() = None;
        *self.error.lock() = None;
    }

    /// Surface a validation error (bad/missing configuration) in the same
    /// field the UI uses for process failures.
    pub fn set_error(&self, message: impl Into<String>) {
        *self.error.lock() = Some(message.into());
    }

    pub fn start(
        &self,
        binary: &Path,
        args: &[String],
        log_path: &Path,
        envs: &[(&str, String)],
    ) -> Result<(), String> {
        self.stop();
        *self.error.lock() = None;
        if let Some(parent) = log_path.parent() {
            if let Err(err) = std::fs::create_dir_all(parent) {
                let message = format!("创建 sidecar 日志目录失败：{err}");
                *self.error.lock() = Some(message.clone());
                return Err(message);
            }
        }
        sanitize_log(log_path);
        let log = match std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
        {
            Ok(log) => log,
            Err(err) => {
                let message = format!("打开 sidecar 日志失败：{err}");
                *self.error.lock() = Some(message.clone());
                return Err(message);
            }
        };
        let log = Arc::new(Mutex::new(log));
        let mut cmd = Command::new(binary);
        cmd.args(args);
        for (key, value) in envs {
            cmd.env(key, value);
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
                let message = if err.raw_os_error() == Some(740) {
                    format!(
                        "启动 {} 失败：需要管理员权限。N2N 的 edge.exe 需要 TAP 网卡并以管理员身份运行；请以管理员启动 MeshDesk 后重试。",
                        binary.display()
                    )
                } else {
                    format!("启动 {} 失败：{err}", binary.display())
                };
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
        *self.binary.lock() = Some(binary.to_path_buf());
        *self.log_path.lock() = Some(log_path.to_path_buf());
        *self.process.lock() = Some(child);
        Ok(())
    }
}

impl Drop for ChildSidecar {
    fn drop(&mut self) {
        if let Some(mut child) = self.process.lock().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn process_alive(pid: u32) -> bool {
    let Ok(output) = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output()
    else {
        return false;
    };
    let pid = pid.to_string();
    String::from_utf8_lossy(&output.stdout).lines().any(|line| {
        // CSV columns: "Image Name","PID","Session Name",...
        line.split("\",\"")
            .nth(1)
            .map(|field| field.trim_matches('"') == pid)
            .unwrap_or(false)
    })
}

fn log_hint(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(16 * 1024)))
        .ok()?;
    let mut data = Vec::new();
    std::io::Read::take(&mut file, 16 * 1024)
        .read_to_end(&mut data)
        .ok()?;
    let text = String::from_utf8_lossy(&data).to_string();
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
    // Deliberately no current-directory fallback: a portable build started
    // from a writable folder must not pick up a replaced binary there.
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

pub fn frp_toml(settings: &FrpSettings, data_dir: &Path) -> String {
    let mut lines = vec![
        format!("serverAddr = {}", quote_toml(settings.server.trim())),
        format!("serverPort = {}", settings.server_port),
        "loginFailExit = false".into(),
        "".into(),
    ];
    if !settings.token.trim().is_empty() {
        lines.push("auth.method = \"token\"".into());
        lines.push(format!(
            "auth.token = {}",
            quote_toml(settings.token.trim())
        ));
    }
    if !settings.user.trim().is_empty() {
        lines.push(format!("user = {}", quote_toml(settings.user.trim())));
    }
    lines.push(String::new());
    let protocol = if settings.protocol.trim().is_empty() {
        "tcp"
    } else {
        settings.protocol.trim()
    };
    lines.push(format!("transport.protocol = {}", quote_toml(protocol)));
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
    let log_to = if settings.log_to.trim().is_empty() {
        "console"
    } else {
        settings.log_to.trim()
    };
    let log_level = if settings.log_level.trim().is_empty() {
        "info"
    } else {
        settings.log_level.trim()
    };
    lines.push(format!("log.to = {}", quote_toml(log_to)));
    lines.push(format!("log.level = {}", quote_toml(log_level)));
    lines.push(format!("log.maxDays = {}", settings.log_max_days.max(1)));
    let log_dir = data_dir.join("logs");
    if log_to.split(',').any(|target| target.trim() == "file") {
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
    if !settings.supernode.trim().is_empty() {
        args.push("-l".into());
        args.push(settings.supernode.trim().to_string());
    }
    if !settings.virtual_ip.trim().is_empty() {
        args.push("-a".into());
        args.push(settings.virtual_ip.trim().to_string());
    }
    // Be explicit: when a key is configured, use ChaCha20 (A4). Omitting -A
    // relies on the build default and makes the encryption mode ambiguous.
    args.push("-A4".into());
    args
}

/// The N2N key is passed through the environment, not argv: on Windows any
/// process running as the same user can read another process's command line.
pub fn n2n_env(settings: &N2nSettings) -> Vec<(&'static str, String)> {
    let key = settings.key.trim();
    if key.is_empty() {
        Vec::new()
    } else {
        vec![("N2N_KEY", key.to_string())]
    }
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
    fn frp_toml_omits_empty_token_and_handles_console_file() {
        let settings = FrpSettings {
            server: "frp.example.com".into(),
            token: String::new(),
            log_to: "console,file".into(),
            ..FrpSettings::default()
        };
        let toml = frp_toml(&settings, Path::new("C:/data"));
        assert!(!toml.contains("auth.token"));
        assert!(toml.contains("log.filePath ="));
        assert!(toml.contains("frpc.log"));
    }

    #[test]
    fn sanitize_log_streams_and_preserves_crlf() {
        let path = std::env::temp_dir().join(format!(
            "meshdesk-sanitize-{}-{}.log",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(
            &path,
            b"network_secret = \"abc\"\r\nplain line\r\nencrypt_key = 'xyz'\r\n",
        )
        .unwrap();
        sanitize_log(&path);
        let clean = std::fs::read(&path).unwrap();
        let text = String::from_utf8(clean).unwrap();
        assert!(!text.contains("abc"));
        assert!(!text.contains("xyz"));
        assert!(text.contains("plain line\r\n"));
        assert_eq!(text.matches("<redacted>").count(), 2);
        let _ = std::fs::remove_file(&path);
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
        assert!(args.contains(&"-A4".to_string()));
        assert!(!args.contains(&"-k".to_string()));
        assert!(!args.iter().any(|arg| arg == "pass"));
        assert_eq!(n2n_env(&settings), vec![("N2N_KEY", "pass".to_string())]);
    }

    #[test]
    fn secrets_are_redacted_from_logs() {
        let line = "network_secret = \"123456\" auth.token = \"abc\"";
        let safe = redact_line(line);
        assert!(!safe.contains("123456"));
        assert!(!safe.contains("abc"));
        assert!(safe.contains("<redacted>"));
    }

    #[test]
    fn redacts_n2n_single_quotes_and_repeated_values() {
        let safe = redact_line("encrypt_key = 'hunter2' community: mesh");
        assert!(!safe.contains("hunter2"));
        assert!(!safe.contains("mesh"));
        assert_eq!(safe.matches("<redacted>").count(), 2);
    }

    #[test]
    fn redacts_logfmt_uppercase_and_all_occurrences() {
        let safe = redact_line("TOKEN = \"T1\" token=T2 auth.token=abc123");
        assert!(!safe.contains("T1"));
        assert!(!safe.contains("T2"));
        assert!(!safe.contains("abc123"));
        assert_eq!(safe.matches("<redacted>").count(), 3);
    }

    #[test]
    fn redacts_socks5_userinfo_only() {
        let safe = redact_line("socks5_proxy = \"socks5://alice:s0ck5-p4ss@0.0.0.0:1080\"");
        assert!(!safe.contains("alice"));
        assert!(!safe.contains("s0ck5-p4ss"));
        assert!(safe.contains("socks5://<redacted>@0.0.0.0:1080"));
    }

    #[test]
    fn does_not_redact_word_boundary_lookalikes() {
        let line = "monkey = \"banana\" keyframe = \"1\" public_key = \"AAAA\"";
        assert_eq!(redact_line(line), line);
    }

    #[test]
    fn non_utf8_log_lines_do_not_stop_the_reader() {
        // The reader uses read_until + from_utf8_lossy; the redactor itself
        // must be able to process a lossy replacement character.
        let lossy = String::from_utf8_lossy(b"token = \"abc\" \xff\n");
        let safe = redact_line(&lossy);
        assert!(!safe.contains("abc"));
        assert!(safe.contains('\u{fffd}'));
    }
}
