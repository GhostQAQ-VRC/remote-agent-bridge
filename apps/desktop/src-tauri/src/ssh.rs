//! Password-authenticated SSH shell sessions for the terminal page.

use crate::dto::SshEventDto;
use crate::runtime::Runtime;
use parking_lot::Mutex;
use russh::client::{self, Handle};
use russh::ChannelMsg;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub struct SshHandle {
    tx: mpsc::UnboundedSender<SshCmd>,
    cancel: CancellationToken,
}

enum SshCmd {
    Data(Vec<u8>),
    Close,
}

pub struct SshManager {
    sessions: Mutex<HashMap<String, SshHandle>>,
    /// Process-wide host-key store. Sharing one map prevents concurrent
    /// sessions from overwriting each other's newly learned fingerprints.
    known_hosts: Arc<Mutex<HashMap<String, String>>>,
    known_path: std::path::PathBuf,
    /// Set when the persisted file could not be parsed. Connections are
    /// refused rather than silently re-running TOFU for every host.
    known_error: Mutex<Option<String>>,
}

impl SshManager {
    pub fn new(data_dir: &std::path::Path) -> Self {
        let known_path = data_dir.join("ssh_known_hosts.json");
        let (known_hosts, known_error) = match load_known_hosts(&known_path) {
            Ok(map) => (map, None),
            Err(err) => {
                let corrupt = data_dir.join("ssh_known_hosts.corrupt.json");
                let _ = std::fs::rename(&known_path, &corrupt);
                let message = format!(
                    "SSH 主机密钥文件损坏（{err}）。已重命名为 {}；请重启 MeshDesk 后重新确认主机密钥。",
                    corrupt.display()
                );
                tracing::error!(%message);
                (HashMap::new(), Some(message))
            }
        };
        Self {
            sessions: Mutex::new(HashMap::new()),
            known_hosts: Arc::new(Mutex::new(known_hosts)),
            known_path,
            known_error: Mutex::new(known_error),
        }
    }

    pub fn count(&self) -> usize {
        self.sessions.lock().len()
    }
}

struct SshClient {
    host: String,
    port: u16,
    known_hosts: Arc<Mutex<HashMap<String, String>>>,
    known_path: std::path::PathBuf,
    /// Filled when a pinned fingerprint changes, so `open()` can return a
    /// specific MITM/reinstall warning instead of a generic connect error.
    mismatch: Arc<Mutex<Option<String>>>,
}

/// Normalize equivalent spellings of the same host so a trailing dot, an IPv6
/// bracket or a non-canonical IPv4 address cannot bypass host-key pinning.
fn normalize_host(host: &str) -> String {
    let mut value = host.trim().to_ascii_lowercase();
    while value.ends_with('.') {
        value.pop();
    }
    let unbracketed = value
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or(&value);
    if let Ok(ip) = unbracketed.parse::<std::net::IpAddr>() {
        return ip.to_string();
    }
    // WHATWG host parsing canonicalises shorthand IPv4 (`127.1`,
    // `2130706433`) and bracketed IPv6. IDN names are converted to punycode
    // so the ASCII and Unicode spellings share one pin.
    match url::Host::parse(&value) {
        Ok(url::Host::Ipv4(ip)) => ip.to_string(),
        Ok(url::Host::Ipv6(ip)) => ip.to_string(),
        Ok(url::Host::Domain(domain)) => idna::domain_to_ascii(&domain).unwrap_or(domain),
        Err(_) => value,
    }
}

fn known_host_key(host: &str, port: u16) -> String {
    let host = normalize_host(host);
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn load_known_hosts(path: &std::path::Path) -> Result<HashMap<String, String>, String> {
    if !path.exists() {
        return Ok(HashMap::new());
    }
    let raw = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    // An existing but empty file is the signature of a truncated write; do
    // not treat it as "no pins yet" and silently re-run TOFU for every host.
    if raw.trim().is_empty() {
        return Err("file is empty".into());
    }
    serde_json::from_str(&raw).map_err(|err| err.to_string())
}

/// Atomic write: `fs::write` truncates before writing, so a crash mid-write
/// would leave invalid JSON and (before this fix) wipe every pin on restart.
fn save_known_hosts(path: &std::path::Path, known: &HashMap<String, String>) {
    let Ok(raw) = serde_json::to_vec_pretty(known) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if let Err(err) = std::fs::write(&tmp, raw) {
        tracing::error!(%err, path = %path.display(), "failed to write SSH known hosts");
        return;
    }
    let _ = std::fs::remove_file(path);
    if let Err(err) = std::fs::rename(&tmp, path) {
        tracing::error!(%err, path = %path.display(), "failed to replace SSH known hosts");
    }
}

#[async_trait::async_trait]
impl client::Handler for SshClient {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        key: &russh::keys::key::PublicKey,
    ) -> Result<bool, Self::Error> {
        let fingerprint = key.fingerprint();
        let host = known_host_key(&self.host, self.port);
        let mut known = self.known_hosts.lock();
        if let Some(expected) = known.get(&host) {
            if expected != &fingerprint {
                tracing::warn!(host = %host, "SSH host key mismatch; refusing connection");
                *self.mismatch.lock() = Some(format!(
                    "SSH 主机密钥已变化（{host}）：原指纹 {expected}，当前指纹 {fingerprint}。\
                     可能是服务器重装，也可能是中间人攻击；确认无误后请删除 ssh_known_hosts.json 中的该条目再连接。"
                ));
                return Ok(false);
            }
            return Ok(true);
        }
        known.insert(host.clone(), fingerprint.clone());
        save_known_hosts(&self.known_path, &known);
        tracing::info!(host = %host, fingerprint = %fingerprint, "SSH host key learned (TOFU)");
        Ok(true)
    }
}

pub struct SshParams {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub cols: u32,
    pub rows: u32,
}

pub async fn open(runtime: Runtime, params: SshParams) -> Result<String, String> {
    if params.host.trim().is_empty() {
        return Err("主机地址不能为空".into());
    }
    if params.username.trim().is_empty() {
        return Err("用户名不能为空".into());
    }
    if let Some(error) = runtime.inner.ssh.known_error.lock().clone() {
        return Err(error);
    }
    let config = Arc::new(client::Config {
        inactivity_timeout: None,
        ..Default::default()
    });
    let mismatch = Arc::new(Mutex::new(None));
    let ssh_client = SshClient {
        host: params.host.trim().to_string(),
        port: params.port,
        known_hosts: runtime.inner.ssh.known_hosts.clone(),
        known_path: runtime.inner.ssh.known_path.clone(),
        mismatch: mismatch.clone(),
    };
    let session: Handle<SshClient> = tokio::time::timeout(
        Duration::from_secs(12),
        client::connect(config, (params.host.as_str(), params.port), ssh_client),
    )
    .await
    .map_err(|_| "SSH 连接超时".to_string())?
    .map_err(|err| {
        mismatch
            .lock()
            .clone()
            .unwrap_or_else(|| format!("SSH 连接失败：{err}"))
    })?;
    let mut session = session;
    let accepted = session
        .authenticate_password(params.username.clone(), params.password)
        .await
        .map_err(|err| format!("SSH 认证失败：{err}"))?;
    if !accepted {
        return Err("SSH 认证失败：用户名或密码错误".into());
    }
    let channel = session
        .channel_open_session()
        .await
        .map_err(|err| format!("打开 SSH 通道失败：{err}"))?;
    channel
        .request_pty(
            true,
            "xterm-256color",
            params.cols.max(20),
            params.rows.max(5),
            0,
            0,
            &[],
        )
        .await
        .map_err(|err| format!("请求终端失败：{err}"))?;
    channel
        .request_shell(true)
        .await
        .map_err(|err| format!("打开 shell 失败：{err}"))?;

    let id = uuid::Uuid::new_v4().to_string();
    let (tx, rx) = mpsc::unbounded_channel();
    let cancel = CancellationToken::new();
    runtime.inner.ssh.sessions.lock().insert(
        id.clone(),
        SshHandle {
            tx,
            cancel: cancel.clone(),
        },
    );
    runtime.emit_ssh(SshEventDto {
        id: id.clone(),
        kind: "opened".into(),
        data: Some(format!(
            "{}@{}:{}",
            params.username.trim(),
            params.host.trim(),
            params.port
        )),
        message: None,
    });
    runtime.emit_state();
    let runtime2 = runtime.clone();
    let id2 = id.clone();
    tokio::spawn(async move {
        let _session = session;
        run_channel(runtime2.clone(), id2.clone(), channel, rx, cancel).await;
        runtime2.inner.ssh.sessions.lock().remove(&id2);
        runtime2.emit_ssh(SshEventDto {
            id: id2,
            kind: "closed".into(),
            data: None,
            message: None,
        });
        runtime2.emit_state();
    });
    Ok(id)
}

async fn run_channel(
    runtime: Runtime,
    id: String,
    mut channel: russh::Channel<russh::client::Msg>,
    mut rx: mpsc::UnboundedReceiver<SshCmd>,
    cancel: CancellationToken,
) {
    let mut writer = channel.make_writer();
    let mut carry: Vec<u8> = Vec::new();
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            cmd = rx.recv() => {
                match cmd {
                    Some(SshCmd::Data(data)) => {
                        if writer.write_all(&data).await.is_err() {
                            runtime.emit_ssh(SshEventDto {
                                id: id.clone(),
                                kind: "error".into(),
                                data: None,
                                message: Some("写入 SSH 通道失败".into()),
                            });
                            break;
                        }
                        let _ = writer.flush().await;
                    }
                    Some(SshCmd::Close) | None => break,
                }
            }
            msg = channel.wait() => {
                match msg {
                    Some(ChannelMsg::Data { data }) => {
                        if let Some(text) = decode_stream(&mut carry, &data) {
                            runtime.emit_ssh(SshEventDto {
                                id: id.clone(),
                                kind: "data".into(),
                                data: Some(text),
                                message: None,
                            });
                        }
                    }
                    Some(ChannelMsg::ExtendedData { data, .. }) => {
                        if let Some(text) = decode_stream(&mut carry, &data) {
                            runtime.emit_ssh(SshEventDto {
                                id: id.clone(),
                                kind: "data".into(),
                                data: Some(text),
                                message: None,
                            });
                        }
                    }
                    Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => break,
                    _ => {}
                }
            }
        }
    }
    let _ = channel.close().await;
}

fn decode_stream(carry: &mut Vec<u8>, data: &[u8]) -> Option<String> {
    carry.extend_from_slice(data);
    match std::str::from_utf8(carry) {
        Ok(text) => {
            let out = text.to_string();
            carry.clear();
            Some(out)
        }
        Err(err) if err.error_len().is_none() => {
            let valid = err.valid_up_to();
            if valid == 0 {
                return None;
            }
            let out = String::from_utf8_lossy(&carry[..valid]).to_string();
            carry.drain(..valid);
            Some(out)
        }
        Err(_) => {
            let out = String::from_utf8_lossy(carry).to_string();
            carry.clear();
            Some(out)
        }
    }
}

pub fn write(runtime: &Runtime, id: &str, data: String) -> Result<(), String> {
    let sessions = runtime.inner.ssh.sessions.lock();
    let handle = sessions
        .get(id)
        .ok_or_else(|| "SSH 会话不存在".to_string())?;
    handle
        .tx
        .send(SshCmd::Data(data.into_bytes()))
        .map_err(|_| "SSH 会话已关闭".to_string())
}

pub fn disconnect(runtime: &Runtime, id: &str) {
    let handle = runtime.inner.ssh.sessions.lock().remove(id);
    if let Some(handle) = handle {
        let _ = handle.tx.send(SshCmd::Close);
        handle.cancel.cancel();
    }
    runtime.emit_state();
}

#[cfg(test)]
mod tests {
    use super::{decode_stream, known_host_key, normalize_host};

    #[test]
    fn corrupt_known_hosts_is_quarantined_and_blocks_connections() {
        let dir = std::env::temp_dir().join(format!(
            "meshdesk-known-hosts-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ssh_known_hosts.json"), b"{not json").unwrap();
        let manager = super::SshManager::new(&dir);
        assert!(manager.known_error.lock().is_some());
        assert!(dir.join("ssh_known_hosts.corrupt.json").exists());
        // A truncated (0-byte) file is also treated as corrupt, not as an
        // empty pin table.
        std::fs::write(dir.join("ssh_known_hosts.json"), b"").unwrap();
        let manager = super::SshManager::new(&dir);
        assert!(manager.known_error.lock().is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn host_key_normalizes_equivalent_spellings() {
        assert_eq!(normalize_host("Example.COM."), "example.com");
        assert_eq!(normalize_host("127.0.0.1"), "127.0.0.1");
        assert_eq!(normalize_host("127.1"), "127.0.0.1");
        assert_eq!(normalize_host("2130706433"), "127.0.0.1");
        assert_eq!(normalize_host("::1"), "::1");
        assert_eq!(normalize_host("пример.рф"), "xn--e1afmkfd.xn--p1ai");
        assert_eq!(known_host_key("[::1]", 22), "[::1]:22");
        assert_eq!(known_host_key("Example.COM.", 22), "example.com:22");
        assert_eq!(known_host_key("example.com", 22), "example.com:22");
    }

    #[test]
    fn utf8_is_reassembled_across_chunks() {
        let text = "中文输出
";
        let bytes = text.as_bytes();
        let mut carry = Vec::new();
        let split = 2;
        let first = decode_stream(&mut carry, &bytes[..split]).unwrap_or_default();
        let second = decode_stream(&mut carry, &bytes[split..]).unwrap_or_default();
        assert_eq!(format!("{first}{second}"), text);
        assert!(carry.is_empty());
    }
}
