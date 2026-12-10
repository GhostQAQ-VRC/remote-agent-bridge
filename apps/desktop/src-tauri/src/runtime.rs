use crate::controller::ControllerHandle;
use crate::dto::*;
use crate::host::HostHandle;
use crate::mcp_server::McpHandle;
use crate::media::{MediaHub, VideoInfo};
use crate::sidecar::ChildSidecar;
use crate::sidecar::SidecarManager;
use crate::ssh::SshManager;
use md_core::device_code;
use md_core::identity::Identity;
use md_core::settings::{
    history_push, upsert_device, DeviceRecord, Persisted, RecentEntry, Settings, TrustedDevice,
};
use md_core::util::{now_ms, platform_name};
use md_underlay::{DiscoveryHandle, LocalPeer};
use parking_lot::Mutex;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone)]
pub struct Runtime {
    pub inner: Arc<RuntimeInner>,
}

pub struct RuntimeInner {
    pub app: AppHandle,
    pub data_dir: PathBuf,
    pub identity: Arc<Identity>,
    pub state: Mutex<Persisted>,
    pub host: Mutex<Option<Arc<HostHandle>>>,
    pub controller: Mutex<Option<ControllerHandle>>,
    pub controller_session: Mutex<Option<SessionDto>>,
    pub host_session: Mutex<Option<SessionDto>>,
    pub discovery: Mutex<Option<Arc<DiscoveryHandle>>>,
    pub mcp: Mutex<Option<McpHandle>>,
    pub mcp_audit: Mutex<Vec<McpAuditDto>>,
    pub mcp_error: Mutex<Option<String>>,
    pub ssh: SshManager,
    pub sidecar: SidecarManager,
    pub n2n_sidecar: ChildSidecar,
    pub frp_sidecar: ChildSidecar,
    pub last_peers: Mutex<String>,
    pub media: MediaHub,
}

impl Runtime {
    pub fn new(
        app: AppHandle,
        data_dir: PathBuf,
        identity: Arc<Identity>,
        mut persisted: Persisted,
        media: MediaHub,
    ) -> Self {
        let settings = &mut persisted.settings;
        if settings.device_name.trim().is_empty() {
            settings.device_name = md_core::util::default_device_name();
        }
        for device in &mut persisted.devices {
            device.code = display_code(&device.code);
        }
        let mut seen_devices = std::collections::HashSet::new();
        persisted
            .devices
            .retain(|device| seen_devices.insert(normalize_code(&device.code)));
        for entry in &mut persisted.history {
            if let Some(code) = &entry.code {
                entry.code = Some(display_code(code));
            }
        }
        for device in &mut persisted.trusted {
            device.code = display_code(&device.code);
        }
        let mut seen_trusted = std::collections::HashSet::new();
        persisted
            .trusted
            .retain(|device| seen_trusted.insert(normalize_code(&device.code)));
        if settings.mcp_token.trim().is_empty() {
            settings.mcp_token = uuid::Uuid::new_v4().simple().to_string();
        }
        if settings.mcp_workspace.trim().is_empty() {
            settings.mcp_workspace = md_mcp::default_workspace().display().to_string();
        }
        let easy = identity.easytier_ip();
        if settings.underlays.easytier.virtual_ip != easy {
            settings.underlays.easytier.virtual_ip = easy;
        }
        let n2n = identity.n2n_ip();
        if settings.underlays.n2n.virtual_ip != n2n {
            settings.underlays.n2n.virtual_ip = n2n;
        }
        let ssh = SshManager::new(&data_dir);
        let runtime = Self {
            inner: Arc::new(RuntimeInner {
                app,
                data_dir,
                identity,
                state: Mutex::new(persisted),
                host: Mutex::new(None),
                controller: Mutex::new(None),
                controller_session: Mutex::new(None),
                host_session: Mutex::new(None),
                discovery: Mutex::new(None),
                mcp: Mutex::new(None),
                mcp_audit: Mutex::new(Vec::new()),
                mcp_error: Mutex::new(None),
                ssh,
                sidecar: SidecarManager::default(),
                n2n_sidecar: ChildSidecar::default(),
                frp_sidecar: ChildSidecar::default(),
                last_peers: Mutex::new("[]".into()),
                media,
            }),
        };
        runtime.save();
        runtime
    }

    pub fn identity(&self) -> &Arc<Identity> {
        &self.inner.identity
    }

    pub fn settings(&self) -> Settings {
        self.inner.state.lock().settings.clone()
    }

    pub fn password_set(&self) -> bool {
        self.inner.state.lock().password_hash.is_some()
    }

    pub fn host_port(&self) -> u16 {
        self.inner
            .host
            .lock()
            .as_ref()
            .map(|host| host.port)
            .unwrap_or_else(|| self.settings().port)
    }

    pub fn save(&self) {
        let state = self.inner.state.lock().clone();
        if let Err(err) = state.save(&self.inner.data_dir) {
            tracing::warn!(%err, "failed to persist state");
        }
    }

    pub fn emit_state(&self) {
        let snapshot = self.snapshot();
        if let Err(err) = self.inner.app.emit("md://state", snapshot) {
            tracing::warn!(%err, "emit state failed");
        }
    }

    pub fn emit_ssh(&self, event: SshEventDto) {
        if let Err(err) = self.inner.app.emit("md://ssh", event) {
            tracing::warn!(%err, "emit ssh event failed");
        }
    }

    pub fn emit_event(&self, event: AppEventDto) {
        if let Err(err) = self.inner.app.emit("md://event", event) {
            tracing::warn!(%err, "emit event failed");
        }
    }

    pub fn toast(&self, tone: &str, message: impl Into<String>) {
        self.emit_event(AppEventDto::Toast {
            tone: tone.to_string(),
            message: message.into(),
        });
    }

    pub fn snapshot(&self) -> SnapshotDto {
        let (settings, first_run, password_set, mut devices, history, trusted) = {
            let state = self.inner.state.lock();
            (
                state.settings.clone(),
                state.first_run,
                state.password_hash.is_some(),
                state.devices.clone(),
                state.history.clone(),
                state.trusted.clone(),
            )
        };
        let host_handle = self.inner.host.lock().clone();
        let host_port = host_handle
            .as_ref()
            .map(|host| host.port)
            .unwrap_or(settings.port);
        let controller_session = self.inner.controller_session.lock().clone();
        let host_session = self.inner.host_session.lock().clone();
        let lan_peers = self
            .inner
            .discovery
            .lock()
            .as_ref()
            .map(|discovery| discovery.peers())
            .unwrap_or_default();
        let lan_codes: HashSet<String> = lan_peers
            .iter()
            .map(|peer| normalize_code(&peer.code))
            .collect();
        let now = now_ms();
        let mut seen_codes = HashSet::new();
        devices.retain(|device| seen_codes.insert(normalize_code(&device.code)));
        for device in &mut devices {
            let online = lan_codes.contains(&normalize_code(&device.code))
                || device
                    .last_seen_at
                    .map(|seen| now.saturating_sub(seen) < 10 * 60 * 1000)
                    .unwrap_or(false);
            device.online = Some(online);
        }

        let incoming_sessions = host_session
            .as_ref()
            .filter(|session| session.phase == "connected")
            .map(|session| IncomingSessionDto {
                id: session.id.clone(),
                peer_name: session.peer.name.clone(),
                peer_code: session.peer.code.clone(),
                platform: session.peer.platform.clone(),
                view_only: session.view_only,
                started_at: session.started_at.unwrap_or(now),
            })
            .into_iter()
            .collect();

        let session = controller_session.or(host_session);

        SnapshotDto {
            identity: IdentityDto {
                name: settings.device_name.clone(),
                code: self.inner.identity.formatted_code(),
                fingerprint: self.inner.identity.fingerprint.clone(),
                platform: platform_name().to_string(),
                public_key: self.inner.identity.public_key_b64.clone(),
            },
            settings,
            host: HostDto {
                listening: host_handle.is_some(),
                port: host_port,
                password_set,
                sessions: incoming_sessions,
            },
            session,
            devices,
            history,
            lan_peers,
            trusted,
            mcp: crate::mcp_server::runtime_state(self),
            ssh_sessions: self.inner.ssh.count(),
            underlay_runtime: UnderlayRuntimeDto {
                easytier: self.inner.sidecar.status(),
                n2n: self.inner.n2n_sidecar.status(),
                frp: self.inner.frp_sidecar.status(),
            },
            version: env!("CARGO_PKG_VERSION").to_string(),
            first_run,
        }
    }

    pub fn local_peer(&self) -> LocalPeer {
        let settings = self.settings();
        let port = self
            .inner
            .host
            .lock()
            .as_ref()
            .map(|host| host.port)
            .unwrap_or(0);
        LocalPeer {
            code: self.inner.identity.formatted_code(),
            name: settings.device_name,
            platform: platform_name().to_string(),
            port,
        }
    }

    pub fn update_discovery_local(&self) {
        if let Some(discovery) = self.inner.discovery.lock().as_ref() {
            discovery.set_local(self.local_peer());
        }
    }

    pub fn start_discovery(&self) {
        if !self.settings().lan_discovery {
            return;
        }
        {
            let guard = self.inner.discovery.lock();
            if guard.is_some() {
                return;
            }
        }
        let handle = Arc::new(DiscoveryHandle::start(self.local_peer()));
        *self.inner.discovery.lock() = Some(handle.clone());
        let runtime = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(3));
            loop {
                ticker.tick().await;
                if runtime.inner.discovery.lock().is_none() {
                    break;
                }
                let peers = handle.peers();
                let json = serde_json::to_string(&peers).unwrap_or_default();
                let changed = {
                    let mut last = runtime.inner.last_peers.lock();
                    if *last != json {
                        *last = json;
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    runtime.emit_state();
                }
            }
        });
        self.update_discovery_local();
        self.emit_state();
    }

    pub fn stop_discovery(&self) {
        if let Some(handle) = self.inner.discovery.lock().take() {
            handle.stop();
        }
        *self.inner.last_peers.lock() = "[]".into();
        self.emit_state();
    }

    pub async fn start_host(&self) -> anyhow::Result<u16> {
        if let Some(host) = self.inner.host.lock().as_ref() {
            return Ok(host.port);
        }
        let port = self.settings().port;
        let handle = crate::host::start(self.clone(), port).await?;
        let actual = handle.port;
        {
            let mut guard = self.inner.host.lock();
            if guard.is_none() {
                *guard = Some(handle);
            }
        }
        self.update_discovery_local();
        self.save();
        self.emit_state();
        Ok(actual)
    }

    pub fn mcp_running(&self) -> bool {
        self.inner.mcp.lock().is_some()
    }

    pub fn mcp_port(&self) -> u16 {
        self.inner
            .mcp
            .lock()
            .as_ref()
            .map(|handle| handle.port)
            .unwrap_or_else(|| self.settings().mcp_port)
    }

    pub fn mcp_error(&self) -> Option<String> {
        self.inner.mcp_error.lock().clone()
    }

    pub fn mcp_audit(&self) -> Vec<McpAuditDto> {
        self.inner.mcp_audit.lock().clone()
    }

    pub fn push_mcp_audit(&self, record: McpAuditDto) {
        {
            let mut audit = self.inner.mcp_audit.lock();
            audit.insert(0, record);
            audit.truncate(50);
        }
        self.emit_state();
    }

    pub async fn start_mcp(&self) -> anyhow::Result<u16> {
        if let Some(handle) = self.inner.mcp.lock().as_ref() {
            return Ok(handle.port);
        }
        let settings = self.settings();
        let token = settings.mcp_token.clone();
        if token.trim().is_empty() {
            anyhow::bail!("MCP 访问令牌为空");
        }
        let handle = crate::mcp_server::start(self.clone(), settings.mcp_port, token).await?;
        let port = handle.port;
        *self.inner.mcp.lock() = Some(handle);
        *self.inner.mcp_error.lock() = None;
        self.emit_state();
        Ok(port)
    }

    pub fn sync_easytier(&self) -> anyhow::Result<()> {
        let settings = self.settings();
        self.inner
            .sidecar
            .start(&settings.underlays.easytier, &self.inner.data_dir)
            .map_err(|err| anyhow::anyhow!(err))?;
        self.emit_state();
        let runtime = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let status = runtime.inner.sidecar.status();
            if !status.running {
                if let Some(error) = status.error {
                    runtime.toast("error", error);
                }
            }
            runtime.emit_state();
        });
        Ok(())
    }

    pub fn start_easytier_elevated(&self) -> anyhow::Result<()> {
        let settings = self.settings();
        if settings.underlays.easytier.no_tun {
            anyhow::bail!("当前是转发模式，不需要管理员启动；请先切换到 TUN 模式");
        }
        self.inner
            .sidecar
            .start_elevated(&settings.underlays.easytier, &self.inner.data_dir)
            .map_err(|err| anyhow::anyhow!(err))?;
        self.emit_state();
        Ok(())
    }

    pub fn stop_easytier(&self) {
        self.inner.sidecar.stop();
        self.emit_state();
    }

    pub fn stop_mcp(&self) {
        let handle = self.inner.mcp.lock().take();
        if let Some(handle) = handle {
            handle.cancel.cancel();
        }
        self.emit_state();
    }

    pub async fn mcp_remote_call(
        &self,
        tool: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let session = self
            .inner
            .controller_session
            .lock()
            .clone()
            .ok_or_else(|| "没有进行中的远程会话".to_string())?;
        if session.phase != "connected" {
            return Err("远程会话尚未建立完成".into());
        }
        if session.view_only || !session.control_allowed {
            return Err("当前会话为仅查看，远端 AI 操作已被拒绝".into());
        }
        let cmd = self
            .inner
            .controller
            .lock()
            .as_ref()
            .map(|handle| handle.cmd.clone())
            .ok_or_else(|| "远程会话控制通道不可用".to_string())?;
        let (tx, rx) = tokio::sync::oneshot::channel();
        cmd.send(crate::controller::ControllerCmd::McpCall {
            tool: tool.to_string(),
            args,
            reply: tx,
        })
        .await
        .map_err(|_| "远程会话已断开".to_string())?;
        match tokio::time::timeout(std::time::Duration::from_secs(120), rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err("远程会话未返回结果".into()),
            Err(_) => Err("远程工具调用超时（120 秒）".into()),
        }
    }

    pub fn stop_host(&self) {
        let handle = self.inner.host.lock().take();
        if let Some(handle) = handle {
            handle.cancel.cancel();
            if let Some(cancel) = handle.session_cancel.lock().take() {
                cancel.cancel();
            }
        }
        self.inner.host_session.lock().take();
        self.update_discovery_local();
        self.emit_state();
    }

    pub fn update_controller_session<F: FnOnce(&mut SessionDto)>(&self, id: &str, update: F) {
        {
            let mut guard = self.inner.controller_session.lock();
            if let Some(session) = guard.as_mut() {
                if session.id == id {
                    update(session);
                }
            }
        }
        self.emit_state();
    }

    pub fn update_host_session<F: FnOnce(&mut SessionDto)>(&self, id: &str, update: F) {
        {
            let mut guard = self.inner.host_session.lock();
            if let Some(session) = guard.as_mut() {
                if session.id == id {
                    update(session);
                }
            }
        }
        self.emit_state();
    }

    pub fn clear_controller(&self, session_id: &str) {
        {
            let matches = self
                .inner
                .controller_session
                .lock()
                .as_ref()
                .map(|session| session.id == session_id)
                .unwrap_or(false);
            if matches {
                *self.inner.controller_session.lock() = None;
            }
        }
        self.emit_state();
    }

    pub fn clear_host_session(&self, session_id: &str) {
        {
            let matches = self
                .inner
                .host_session
                .lock()
                .as_ref()
                .map(|session| session.id == session_id)
                .unwrap_or(false);
            if matches {
                *self.inner.host_session.lock() = None;
            }
        }
        self.emit_state();
    }

    pub fn add_trusted_peer(
        &self,
        code: String,
        name: String,
        platform: String,
        fingerprint: String,
    ) {
        let code = display_code(&code);
        let now = now_ms();
        {
            let mut state = self.inner.state.lock();
            state
                .trusted
                .retain(|device| normalize_code(&device.code) != code);
            state.trusted.push(TrustedDevice {
                code: code.clone(),
                name: name.clone(),
                platform: platform.clone(),
                trusted_at: now,
                fingerprint: fingerprint.clone(),
            });
            upsert_device(
                &mut state.devices,
                DeviceRecord {
                    code,
                    name,
                    platform,
                    trusted: true,
                    online: Some(true),
                    last_seen_at: Some(now),
                    last_route: None,
                    last_addr: None,
                    rtt_ms: None,
                    favorite: None,
                },
            );
        }
        self.save();
        self.emit_state();
    }

    pub fn remove_trusted(&self, code: &str) {
        let code = normalize_code(code);
        {
            let mut state = self.inner.state.lock();
            state
                .trusted
                .retain(|device| normalize_code(&device.code) != code);
            if let Some(device) = state
                .devices
                .iter_mut()
                .find(|device| normalize_code(&device.code) == code)
            {
                device.trusted = false;
            }
        }
        self.save();
        self.emit_state();
    }

    pub fn record_device(
        &self,
        code: &str,
        name: &str,
        platform: &str,
        route: &str,
        addr: &str,
        rtt_ms: Option<u32>,
    ) {
        let code = display_code(code);
        let now = now_ms();
        {
            let mut state = self.inner.state.lock();
            upsert_device(
                &mut state.devices,
                DeviceRecord {
                    code,
                    name: name.to_string(),
                    platform: platform.to_string(),
                    trusted: false,
                    online: Some(true),
                    last_seen_at: Some(now),
                    last_route: Some(route.to_string()),
                    last_addr: Some(addr.to_string()),
                    rtt_ms,
                    favorite: None,
                },
            );
        }
        self.save();
    }

    pub fn push_history(&self, entry: RecentEntry) {
        {
            let mut state = self.inner.state.lock();
            history_push(&mut state.history, entry);
        }
        self.save();
        self.emit_state();
    }

    pub fn set_fullscreen(&self, fullscreen: bool) {
        if let Some(window) = self.inner.app.get_webview_window("main") {
            let _ = window.set_fullscreen(fullscreen);
        }
    }

    pub fn sync_n2n(&self) -> anyhow::Result<()> {
        let settings = self.settings();
        if !settings.underlays.n2n.enabled {
            self.stop_n2n();
            return Ok(());
        }
        let n2n = &settings.underlays.n2n;
        // edge.exe silently falls back to the public supernode
        // `ouno.eu.org:10084` when -l is omitted, and sends plaintext when -k
        // is omitted. Never let an "enabled" toggle mean "public and
        // unencrypted".
        let validation = if n2n.community.trim().is_empty() {
            Some("N2N Community 不能为空".to_string())
        } else if n2n.supernode.trim().is_empty() {
            Some("N2N Supernode 不能为空；留空会连接公共 supernode".to_string())
        } else if n2n.key.trim().is_empty() {
            Some("N2N 加密密钥不能为空；留空会以明文传输".to_string())
        } else {
            None
        };
        if let Some(message) = validation {
            self.inner.n2n_sidecar.set_error(message.clone());
            anyhow::bail!(message);
        }
        let Some(binary) = crate::sidecar::find_n2n() else {
            let message = "未找到 edge.exe；请确认 n2n 随客户端一起安装".to_string();
            self.inner.n2n_sidecar.set_error(message.clone());
            anyhow::bail!(message);
        };
        let log = self.inner.data_dir.join("logs").join("n2n.log");
        self.inner
            .n2n_sidecar
            .start(
                &binary,
                &crate::sidecar::n2n_args(n2n),
                &log,
                &crate::sidecar::n2n_env(n2n),
            )
            .map_err(|err| anyhow::anyhow!(err))?;
        self.emit_state();
        self.watch_sidecar_exit("N2N");
        Ok(())
    }

    pub fn stop_n2n(&self) {
        self.inner.n2n_sidecar.stop();
        self.emit_state();
    }

    pub fn sync_frp(&self) -> anyhow::Result<()> {
        let settings = self.settings();
        if !settings.underlays.frp.enabled {
            self.stop_frp();
            return Ok(());
        }
        let frp = &settings.underlays.frp;
        let validation = if frp.server.trim().is_empty() {
            Some("FRP 服务器地址为空".to_string())
        } else if frp.server_port == 0 {
            Some("FRP 服务器端口不能为 0".to_string())
        } else {
            let protocol = if frp.protocol.trim().is_empty() {
                "tcp"
            } else {
                frp.protocol.trim()
            };
            if !matches!(protocol, "tcp" | "kcp" | "quic" | "websocket" | "wss") {
                Some(format!("不支持的 FRP 传输协议：{protocol}"))
            } else {
                None
            }
        };
        if let Some(message) = validation {
            self.inner.frp_sidecar.set_error(message.clone());
            anyhow::bail!(message);
        }
        let Some(binary) = crate::sidecar::find_frp() else {
            let message = "未找到 frpc.exe；请确认 FRP 随客户端一起安装".to_string();
            self.inner.frp_sidecar.set_error(message.clone());
            anyhow::bail!(message);
        };
        let config = self.inner.data_dir.join("sidecars").join("frpc.toml");
        if let Some(parent) = config.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&config, crate::sidecar::frp_toml(frp, &self.inner.data_dir))
            .map_err(|err| anyhow::anyhow!("写入 frpc.toml 失败：{err}"))?;
        // frpc has its own file writer (`log.to` contains `file`) with its own
        // rotation. Keep MeshDesk's redacted pipe output in a different file so
        // two writers never share one handle. Scrub any secrets left in frpc's
        // own file by a previous run before it is reopened.
        let logs = self.inner.data_dir.join("logs");
        crate::sidecar::sanitize_log(&logs.join("frpc.log"));
        let log = logs.join("frpc.console.log");
        self.inner
            .frp_sidecar
            .start(
                &binary,
                &["-c".into(), config.display().to_string()],
                &log,
                &[],
            )
            .map_err(|err| anyhow::anyhow!(err))?;
        self.emit_state();
        self.watch_sidecar_exit("FRP");
        Ok(())
    }

    pub fn stop_frp(&self) {
        self.inner.frp_sidecar.stop();
        self.emit_state();
    }

    /// Re-check a freshly started sidecar after it has had time to fail
    /// (missing TAP driver, unreachable relay, invalid config). Without this
    /// the UI keeps showing "运行中" until the next user action.
    fn watch_sidecar_exit(&self, kind: &'static str) {
        let runtime = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let status = match kind {
                "N2N" => runtime.inner.n2n_sidecar.status(),
                _ => runtime.inner.frp_sidecar.status(),
            };
            if !status.running {
                if let Some(error) = status.error {
                    runtime.toast("error", format!("{kind} 已退出：{error}"));
                }
            }
            runtime.emit_state();
        });
    }

    /// Periodically refresh sidecar status so a crashed process is reflected in
    /// the UI even when no settings change triggers a snapshot.
    pub fn start_sidecar_monitor(&self) {
        let runtime = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(5));
            let mut last = String::new();
            loop {
                ticker.tick().await;
                let status = serde_json::json!({
                    "easytier": runtime.inner.sidecar.status(),
                    "n2n": runtime.inner.n2n_sidecar.status(),
                    "frp": runtime.inner.frp_sidecar.status(),
                });
                let json = status.to_string();
                if json != last {
                    last = json;
                    runtime.emit_state();
                }
            }
        });
    }

    pub fn shutdown(&self) {
        self.stop_host();
        self.stop_mcp();
        self.stop_easytier();
        self.stop_n2n();
        self.stop_frp();
        self.stop_discovery();
        if let Some(controller) = self.inner.controller.lock().take() {
            controller.cancel.cancel();
        }
        self.save();
    }

    pub fn set_video_info(&self, width: u32, height: u32, display_id: i32, codec: &str) {
        self.inner.media.set_info(VideoInfo {
            width,
            height,
            codec: codec.to_string(),
            display_id,
        });
    }
}

/// Format a code for display/storage: 18 uppercase Base32 chars grouped in 6s.
pub fn display_code(code: &str) -> String {
    device_code::format(&normalize_code(code))
}

pub fn normalize_code(code: &str) -> String {
    device_code::normalize(code).unwrap_or_else(|| {
        code.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_uppercase())
            .collect()
    })
}
