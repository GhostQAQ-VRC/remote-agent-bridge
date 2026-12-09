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

#[derive(Default)]
pub struct SshManager {
    sessions: Mutex<HashMap<String, SshHandle>>,
}

impl SshManager {
    pub fn count(&self) -> usize {
        self.sessions.lock().len()
    }
}

struct SshClient {
    host: String,
    port: u16,
    known_hosts: Arc<Mutex<HashMap<String, String>>>,
    known_path: std::path::PathBuf,
}

fn known_host_key(host: &str, port: u16) -> String {
    format!("{}:{}", host.trim().to_ascii_lowercase(), port)
}

fn load_known_hosts(path: &std::path::Path) -> HashMap<String, String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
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
                return Ok(false);
            }
            return Ok(true);
        }
        known.insert(host.clone(), fingerprint.clone());
        if let Ok(raw) = serde_json::to_vec_pretty(&*known) {
            let _ = std::fs::write(&self.known_path, raw);
        }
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
    let config = Arc::new(client::Config {
        inactivity_timeout: None,
        ..Default::default()
    });
    let known_path = runtime.inner.data_dir.join("ssh_known_hosts.json");
    let ssh_client = SshClient {
        host: params.host.trim().to_string(),
        port: params.port,
        known_hosts: Arc::new(Mutex::new(load_known_hosts(&known_path))),
        known_path,
    };
    let session: Handle<SshClient> = tokio::time::timeout(
        Duration::from_secs(12),
        client::connect(config, (params.host.as_str(), params.port), ssh_client),
    )
    .await
    .map_err(|_| "SSH 连接超时".to_string())?
    .map_err(|err| format!("SSH 连接失败：{err}"))?;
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
    use super::decode_stream;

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
