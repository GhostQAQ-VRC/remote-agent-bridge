use crate::controller::{self, ConnectRequest, ControllerCmd};
use crate::dto::*;
use crate::host::HostDecision;
use crate::runtime::{normalize_code, Runtime};
use md_core::crypto::hash_password;
use md_core::settings::Settings;
use tauri::{Manager, State};
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn get_state(runtime: State<'_, Runtime>) -> SnapshotDto {
    runtime.snapshot()
}

#[tauri::command(rename_all = "camelCase")]
pub async fn ssh_connect(
    runtime: State<'_, Runtime>,
    host: String,
    port: u16,
    username: String,
    password: String,
    cols: u32,
    rows: u32,
) -> Result<String, String> {
    let runtime = (*runtime).clone();
    crate::ssh::open(
        runtime,
        crate::ssh::SshParams {
            host,
            port,
            username,
            password,
            cols,
            rows,
        },
    )
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub fn ssh_write(runtime: State<'_, Runtime>, id: String, data: String) -> Result<(), String> {
    crate::ssh::write(&runtime, &id, data)
}

#[tauri::command(rename_all = "camelCase")]
pub fn ssh_disconnect(runtime: State<'_, Runtime>, id: String) {
    crate::ssh::disconnect(&runtime, &id);
}

#[tauri::command]
pub async fn start_easytier_elevated(runtime: State<'_, Runtime>) -> Result<(), String> {
    let runtime = (*runtime).clone();
    tauri::async_runtime::spawn_blocking(move || {
        runtime
            .start_easytier_elevated()
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| format!("task failed: {err}"))?
}

#[tauri::command]
pub fn get_easytier_toml(runtime: State<'_, Runtime>) -> String {
    let settings = runtime.settings();
    crate::easytier_config::easytier_toml(&settings.underlays.easytier, &runtime.inner.data_dir)
}

#[tauri::command]
pub fn get_codec_caps() -> CodecCapsDto {
    let local_refresh_hz = md_capture::list_displays()
        .ok()
        .and_then(|displays| {
            displays
                .iter()
                .find(|display| display.primary)
                .or_else(|| displays.first())
                .map(|display| display.refresh_hz)
        })
        .unwrap_or(60);
    CodecCapsDto {
        h264_hardware: md_codec::h264_hw::encoder_name(),
        h265_encode: md_codec::hevc::available(),
        local_refresh_hz,
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_settings(
    runtime: State<'_, Runtime>,
    settings: Settings,
) -> Result<SnapshotDto, String> {
    let runtime = (*runtime).clone();
    let old = runtime.settings();
    let mut next = settings;
    next.device_name = next.device_name.trim().to_string();
    if next.device_name.is_empty() {
        next.device_name = md_core::util::default_device_name();
    }
    if next.port < 1024 {
        return Err("端口需要大于 1023".into());
    }
    if next.mcp_port < 1024 {
        return Err("MCP 端口需要大于 1023".into());
    }
    if next.mcp_token.trim().is_empty() {
        next.mcp_token = uuid::Uuid::new_v4().simple().to_string();
    }
    if next.mcp_workspace.trim().is_empty() {
        next.mcp_workspace = md_mcp::default_workspace().display().to_string();
    }
    // Try autostart first, but never discard the rest of the user's settings
    // if the registry write fails. On failure, revert just this flag, save the
    // remaining changes, then report the error so the UI can toast it and
    // refresh.
    let mut autostart_error = None;
    if old.start_with_windows != next.start_with_windows {
        let manager = runtime.inner.app.autolaunch();
        let result = if next.start_with_windows {
            manager.enable()
        } else {
            manager.disable()
        };
        if let Err(err) = result {
            next.start_with_windows = old.start_with_windows;
            autostart_error = Some(format!("设置开机启动失败：{err}"));
        }
    }
    {
        let mut state = runtime.inner.state.lock();
        state.settings = next.clone();
    }
    runtime.save();

    if old.lan_discovery != next.lan_discovery {
        if next.lan_discovery {
            runtime.start_discovery();
        } else {
            runtime.stop_discovery();
        }
    }
    runtime.update_discovery_local();

    let easytier_changed = serde_json::to_string(&old.underlays.easytier).ok()
        != serde_json::to_string(&next.underlays.easytier).ok();
    if easytier_changed {
        if next.underlays.easytier.enabled {
            if let Err(err) = runtime.sync_easytier() {
                runtime.toast("error", format!("EasyTier 启动失败：{err}"));
            }
        } else {
            runtime.stop_easytier();
        }
    }

    let n2n_changed = serde_json::to_string(&old.underlays.n2n).ok()
        != serde_json::to_string(&next.underlays.n2n).ok();
    if n2n_changed {
        if next.underlays.n2n.enabled {
            if let Err(err) = runtime.sync_n2n() {
                runtime.toast("error", format!("N2N 启动失败：{err}"));
            }
        } else {
            runtime.stop_n2n();
        }
    }

    let frp_changed = serde_json::to_string(&old.underlays.frp).ok()
        != serde_json::to_string(&next.underlays.frp).ok();
    if frp_changed {
        if next.underlays.frp.enabled {
            if let Err(err) = runtime.sync_frp() {
                runtime.toast("error", format!("FRP 启动失败：{err}"));
            }
        } else {
            runtime.stop_frp();
        }
    }

    if next.host_enabled {
        if !runtime.password_set() {
            runtime.toast("warn", "请先设置连接密码");
            let mut state = runtime.inner.state.lock();
            state.settings.host_enabled = false;
            drop(state);
            runtime.save();
        } else if !old.host_enabled || old.port != next.port {
            runtime.stop_host();
            if let Err(err) = runtime.start_host().await {
                runtime.toast("error", format!("无法启动监听：{err}"));
                let mut state = runtime.inner.state.lock();
                state.settings.host_enabled = false;
                drop(state);
                runtime.save();
            }
        }
    } else if old.host_enabled {
        runtime.stop_host();
    }

    let mcp_restart = next.mcp_enabled
        && (!old.mcp_enabled || old.mcp_port != next.mcp_port || old.mcp_token != next.mcp_token);
    if mcp_restart {
        runtime.stop_mcp();
        if let Err(err) = runtime.start_mcp().await {
            *runtime.inner.mcp_error.lock() = Some(err.to_string());
            runtime.toast("error", format!("无法启动 MCP 服务：{err}"));
        }
    } else if !next.mcp_enabled && old.mcp_enabled {
        runtime.stop_mcp();
        *runtime.inner.mcp_error.lock() = None;
    }
    runtime.emit_state();
    if let Some(err) = autostart_error {
        return Err(err);
    }
    Ok(runtime.snapshot())
}

#[tauri::command]
pub fn get_frp_toml(runtime: State<'_, Runtime>) -> String {
    let settings = runtime.settings();
    crate::sidecar::frp_toml(&settings.underlays.frp, &runtime.inner.data_dir)
}

#[tauri::command(rename_all = "camelCase")]
pub fn set_device_name(runtime: State<'_, Runtime>, name: String) -> Result<(), String> {
    let runtime = (*runtime).clone();
    let name = name.trim();
    if name.is_empty() {
        return Err("设备名称不能为空".into());
    }
    {
        let mut state = runtime.inner.state.lock();
        state.settings.device_name = name.to_string();
    }
    runtime.save();
    runtime.update_discovery_local();
    runtime.emit_state();
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn set_password(runtime: State<'_, Runtime>, password: String) -> Result<(), String> {
    let runtime = (*runtime).clone();
    if password.chars().count() < 8 {
        return Err("密码至少需要 8 位".into());
    }
    let hash = hash_password(&password).map_err(|err| err.to_string())?;
    {
        let mut state = runtime.inner.state.lock();
        state.password_hash = Some(hash);
    }
    runtime.save();
    runtime.emit_state();
    Ok(())
}

#[tauri::command]
pub fn clear_password(runtime: State<'_, Runtime>) -> Result<(), String> {
    let runtime = (*runtime).clone();
    {
        let mut state = runtime.inner.state.lock();
        state.password_hash = None;
        state.settings.host_enabled = false;
    }
    runtime.stop_host();
    runtime.save();
    runtime.emit_state();
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub async fn finish_setup(
    runtime: State<'_, Runtime>,
    name: String,
    password: Option<String>,
) -> Result<(), String> {
    let runtime = (*runtime).clone();
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("设备名称不能为空".into());
    }
    {
        let mut state = runtime.inner.state.lock();
        state.settings.device_name = name;
        state.first_run = false;
        match password {
            Some(password) if !password.is_empty() => {
                if password.chars().count() < 8 {
                    return Err("密码至少需要 8 位".into());
                }
                state.password_hash =
                    Some(hash_password(&password).map_err(|err| err.to_string())?);
                state.settings.host_enabled = true;
            }
            _ => {
                state.settings.host_enabled = false;
            }
        }
    }
    runtime.save();
    if runtime.settings().host_enabled {
        if let Err(err) = runtime.start_host().await {
            runtime.toast("error", format!("无法启动监听：{err}"));
        }
    }
    runtime.emit_state();
    Ok(())
}

#[tauri::command]
pub async fn start_host(runtime: State<'_, Runtime>) -> Result<(), String> {
    let runtime = (*runtime).clone();
    if !runtime.password_set() {
        return Err("请先设置连接密码".into());
    }
    runtime.start_host().await.map_err(|err| err.to_string())?;
    {
        let mut state = runtime.inner.state.lock();
        state.settings.host_enabled = true;
    }
    runtime.save();
    runtime.emit_state();
    Ok(())
}

#[tauri::command]
pub fn stop_host(runtime: State<'_, Runtime>) -> Result<(), String> {
    let runtime = (*runtime).clone();
    runtime.stop_host();
    {
        let mut state = runtime.inner.state.lock();
        state.settings.host_enabled = false;
    }
    runtime.save();
    runtime.emit_state();
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn connect(
    runtime: State<'_, Runtime>,
    target: String,
    method: String,
    password: Option<String>,
    view_only: bool,
) -> Result<(), String> {
    let runtime = (*runtime).clone();
    let target = target.trim().to_string();
    if target.is_empty() {
        return Err("请输入设备码或地址".into());
    }
    if runtime.inner.controller.lock().is_some() {
        return Err("已有进行中的会话".into());
    }
    let settings = runtime.settings();
    let (name, platform) = lookup_peer(&runtime, &target);
    let session = SessionDto {
        id: uuid::Uuid::new_v4().to_string(),
        phase: "resolving".into(),
        direction: "outgoing".into(),
        peer: PeerDto {
            code: crate::runtime::display_code(&target),
            name: name.unwrap_or_else(|| target.clone()),
            platform,
            sas: None,
        },
        route: None,
        candidates: vec![],
        stats: None,
        view_only,
        control_allowed: !view_only,
        clipboard: settings.clipboard_default,
        displays: vec![],
        display_id: 0,
        started_at: None,
        error: None,
    };
    controller::start(
        runtime,
        ConnectRequest {
            target,
            method,
            password,
            view_only,
        },
        session,
    );
    Ok(())
}

fn lookup_peer(runtime: &Runtime, target: &str) -> (Option<String>, String) {
    if target.contains(':') || target.contains('.') || target.starts_with('[') {
        return (None, "windows".into());
    }
    let code = normalize_code(target);
    if let Some(device) = runtime
        .inner
        .state
        .lock()
        .devices
        .iter()
        .find(|device| normalize_code(&device.code) == code)
    {
        return (Some(device.name.clone()), device.platform.clone());
    }
    if let Some(peer) = runtime
        .inner
        .discovery
        .lock()
        .as_ref()
        .and_then(|discovery| {
            discovery
                .peers()
                .into_iter()
                .find(|peer| normalize_code(&peer.code) == code)
        })
    {
        return (Some(peer.name), peer.platform);
    }
    (None, "windows".into())
}

#[tauri::command]
pub fn cancel_connect(runtime: State<'_, Runtime>) -> Result<(), String> {
    let runtime = (*runtime).clone();
    if let Some(handle) = runtime.inner.controller.lock().as_ref() {
        let _ = handle.cmd.try_send(ControllerCmd::Disconnect);
        handle.cancel.cancel();
    }
    Ok(())
}

#[tauri::command]
pub fn disconnect(runtime: State<'_, Runtime>) -> Result<(), String> {
    let runtime = (*runtime).clone();
    if let Some(handle) = runtime.inner.controller.lock().as_ref() {
        let _ = handle.cmd.try_send(ControllerCmd::Disconnect);
    }
    if let Some(host) = runtime.inner.host.lock().as_ref() {
        if let Some(cancel) = host.session_cancel.lock().take() {
            cancel.cancel();
        }
    }
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn submit_password(
    runtime: State<'_, Runtime>,
    password: String,
    remember: bool,
) -> Result<(), String> {
    let runtime = (*runtime).clone();
    if let Some(handle) = runtime.inner.controller.lock().as_ref() {
        let _ = handle
            .cmd
            .try_send(ControllerCmd::Password { password, remember });
    }
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn respond_host_auth(
    runtime: State<'_, Runtime>,
    request_id: String,
    approve: bool,
    permission: String,
) -> Result<(), String> {
    let runtime = (*runtime).clone();
    let host = runtime.inner.host.lock().clone();
    let Some(host) = host else {
        return Err("主机未在监听".into());
    };
    let sender = host.pending.lock().remove(&request_id);
    if let Some(sender) = sender {
        let _ = sender.send(HostDecision {
            approve,
            permission,
        });
    }
    Ok(())
}

#[tauri::command]
pub fn read_clipboard() -> Result<String, String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|err| err.to_string())?;
    clipboard.get_text().map_err(|err| err.to_string())
}

#[tauri::command(rename_all = "camelCase")]
pub fn send_pointer(
    runtime: State<'_, Runtime>,
    x: i32,
    y: i32,
    display_id: i32,
    buttons: u32,
    wheel: i32,
) -> Result<(), String> {
    let runtime = (*runtime).clone();
    if let Some(handle) = runtime.inner.controller.lock().as_ref() {
        let _ = handle.cmd.try_send(ControllerCmd::Pointer {
            x,
            y,
            display_id,
            buttons,
            wheel,
        });
    }
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn send_key(
    runtime: State<'_, Runtime>,
    down: bool,
    scancode: u32,
    extended: bool,
) -> Result<(), String> {
    let runtime = (*runtime).clone();
    if let Some(handle) = runtime.inner.controller.lock().as_ref() {
        let _ = handle.cmd.try_send(ControllerCmd::Key {
            down,
            scancode,
            extended,
        });
    }
    Ok(())
}

#[tauri::command]
pub async fn request_control(runtime: State<'_, Runtime>) -> Result<(), String> {
    let runtime = (*runtime).clone();
    let session = runtime.inner.controller_session.lock().clone();
    let Some(session) = session else {
        return Err("当前没有进行中的会话".into());
    };
    if session.peer.code.is_empty() {
        return Err("缺少对方设备码，无法自动重连".into());
    }
    if let Some(handle) = runtime.inner.controller.lock().as_ref() {
        let _ = handle.cmd.try_send(ControllerCmd::Disconnect);
        handle.cancel.cancel();
    }
    for _ in 0..80 {
        if runtime.inner.controller.lock().is_none() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    if runtime.inner.controller.lock().is_some() {
        return Err("当前会话尚未结束，请稍后重试".into());
    }
    // Let the previous task emit its final event before the new session starts.
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    let settings = runtime.settings();
    let target = session.peer.code.clone();
    let peer_name = session.peer.name.clone();
    let peer_platform = session.peer.platform.clone();
    let new_session = SessionDto {
        id: uuid::Uuid::new_v4().to_string(),
        phase: "resolving".into(),
        direction: "outgoing".into(),
        peer: PeerDto {
            code: target.clone(),
            name: peer_name,
            platform: peer_platform,
            sas: None,
        },
        route: None,
        candidates: vec![],
        stats: None,
        view_only: false,
        control_allowed: true,
        clipboard: settings.clipboard_default,
        displays: vec![],
        display_id: 0,
        started_at: None,
        error: None,
    };
    controller::start(
        runtime,
        ConnectRequest {
            target,
            method: "auto".into(),
            password: None,
            view_only: false,
        },
        new_session,
    );
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn set_view_only(runtime: State<'_, Runtime>, view_only: bool) -> Result<(), String> {
    let runtime = (*runtime).clone();
    if let Some(handle) = runtime.inner.controller.lock().as_ref() {
        let _ = handle.cmd.try_send(ControllerCmd::ViewOnly(view_only));
    }
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn set_clipboard_sync(runtime: State<'_, Runtime>, enabled: bool) -> Result<(), String> {
    let runtime = (*runtime).clone();
    if let Some(handle) = runtime.inner.controller.lock().as_ref() {
        let _ = handle.cmd.try_send(ControllerCmd::Clipboard(enabled));
    }
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn select_display(runtime: State<'_, Runtime>, display_id: i32) -> Result<(), String> {
    let runtime = (*runtime).clone();
    if let Some(handle) = runtime.inner.controller.lock().as_ref() {
        let _ = handle
            .cmd
            .try_send(ControllerCmd::SelectDisplay(display_id));
    }
    Ok(())
}

#[tauri::command]
pub fn set_quality(runtime: State<'_, Runtime>, quality: String) -> Result<(), String> {
    let runtime = (*runtime).clone();
    if let Some(handle) = runtime.inner.controller.lock().as_ref() {
        let _ = handle.cmd.try_send(ControllerCmd::Quality(quality));
    }
    Ok(())
}

#[tauri::command]
pub fn get_video_bridge(runtime: State<'_, Runtime>) -> VideoBridgeDto {
    VideoBridgeDto {
        url: runtime.inner.media.url().to_string(),
        token: runtime.inner.media.token().to_string(),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub fn add_trusted(
    runtime: State<'_, Runtime>,
    code: String,
    name: String,
    platform: String,
) -> Result<(), String> {
    let runtime = (*runtime).clone();
    runtime.add_trusted_peer(code, name, platform, String::new());
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn remove_trusted(runtime: State<'_, Runtime>, code: String) -> Result<(), String> {
    let runtime = (*runtime).clone();
    runtime.remove_trusted(&code);
    Ok(())
}

#[tauri::command]
pub fn share_info(runtime: State<'_, Runtime>) -> ShareInfoDto {
    ShareInfoDto {
        code: runtime.inner.identity.formatted_code(),
        lan: md_underlay::local_ipv4_addresses(),
        port: runtime.host_port(),
    }
}

#[tauri::command]
pub fn open_logs(runtime: State<'_, Runtime>) -> Result<(), String> {
    let dir = runtime.inner.data_dir.join("logs");
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&dir)
            .spawn()
            .map_err(|err| err.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        Err("请在文件管理器中打开日志目录".into())
    }
}

#[tauri::command(rename_all = "camelCase")]
pub fn set_fullscreen(runtime: State<'_, Runtime>, fullscreen: bool) -> Result<(), String> {
    runtime.set_fullscreen(fullscreen);
    Ok(())
}

#[tauri::command(rename_all = "camelCase")]
pub fn window_control(runtime: State<'_, Runtime>, action: String) -> Result<(), String> {
    let app = runtime.inner.app.clone();
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    match action.as_str() {
        "minimize" => {
            let _ = window.minimize();
        }
        "maximize" => {
            if window.is_maximized().unwrap_or(false) {
                let _ = window.unmaximize();
            } else {
                let _ = window.maximize();
            }
        }
        "close" => {
            runtime.save();
            let _ = window.close();
        }
        _ => {}
    }
    Ok(())
}
