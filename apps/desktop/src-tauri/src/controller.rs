use crate::dto::{AppEventDto, CandidateDto, PeerDto, RouteDto, SessionDto, StatsDto};
use crate::runtime::{normalize_code, Runtime};
use md_core::device_code;
use md_core::framing::{FrameType, MediaHeader};
use md_core::identity::Identity;
use md_core::pb;
use md_core::protocol;
use md_core::settings::RecentEntry;
use md_core::util::{fingerprint, now_ms};
use md_transport::{client_handshake, SecureConnection};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

pub struct ControllerHandle {
    pub id: String,
    pub cmd: mpsc::Sender<ControllerCmd>,
    pub cancel: CancellationToken,
}

pub enum ControllerCmd {
    Pointer {
        x: i32,
        y: i32,
        display_id: i32,
        buttons: u32,
        wheel: i32,
    },
    Key {
        down: bool,
        scancode: u32,
        extended: bool,
    },
    Password {
        password: String,
        remember: bool,
    },
    ViewOnly(bool),
    Clipboard(bool),
    SelectDisplay(i32),
    Quality(String),
    McpCall {
        tool: String,
        args: serde_json::Value,
        reply: oneshot::Sender<Result<serde_json::Value, String>>,
    },
    Disconnect,
}

pub struct ConnectRequest {
    pub target: String,
    pub method: String,
    pub password: Option<String>,
    pub view_only: bool,
}

struct Context {
    peer: PeerDto,
    route: Option<RouteDto>,
    started_at: Option<u64>,
    width: u32,
    height: u32,
    codec: String,
}

pub fn start(runtime: Runtime, request: ConnectRequest, session: SessionDto) {
    let id = session.id.clone();
    *runtime.inner.controller_session.lock() = Some(session.clone());
    runtime.emit_state();
    let (tx, rx) = mpsc::channel(256);
    let cancel = CancellationToken::new();
    *runtime.inner.controller.lock() = Some(ControllerHandle {
        id: id.clone(),
        cmd: tx,
        cancel: cancel.clone(),
    });
    tauri::async_runtime::spawn(async move {
        run(runtime, request, session, rx, cancel).await;
    });
}

async fn run(
    runtime: Runtime,
    request: ConnectRequest,
    session: SessionDto,
    mut cmd_rx: mpsc::Receiver<ControllerCmd>,
    cancel: CancellationToken,
) {
    let id = session.id.clone();
    let mut ctx = Context {
        peer: session.peer.clone(),
        route: None,
        started_at: None,
        width: 0,
        height: 0,
        codec: "h264".into(),
    };
    let outcome = run_inner(&runtime, &request, &id, &mut cmd_rx, &cancel, &mut ctx).await;

    let canceled = cancel.is_cancelled();
    let (reason, kind) = match outcome {
        Ok(reason) => {
            if canceled {
                ("已取消连接".to_string(), "local".to_string())
            } else {
                (reason, "remote".to_string())
            }
        }
        Err(err) => {
            if canceled {
                ("已取消连接".to_string(), "local".to_string())
            } else {
                (err.to_string(), "error".to_string())
            }
        }
    };

    if let Some(started_at) = ctx.started_at {
        let route_kind = ctx
            .route
            .as_ref()
            .map(|route| route.kind.clone())
            .unwrap_or_else(|| "direct".into());
        runtime.push_history(RecentEntry {
            id: id.clone(),
            code: if ctx.peer.code.is_empty() {
                None
            } else {
                Some(ctx.peer.code.clone())
            },
            name: ctx.peer.name.clone(),
            platform: ctx.peer.platform.clone(),
            route: route_kind.clone(),
            addr: ctx.route.as_ref().map(|route| route.addr.clone()),
            at: started_at,
            duration_ms: now_ms().saturating_sub(started_at),
            status: if kind == "error" {
                "failed".into()
            } else {
                "ok".into()
            },
            width: Some(ctx.width),
            height: Some(ctx.height),
        });
        if let Some(route) = ctx.route.clone() {
            runtime.record_device(
                &ctx.peer.code,
                &ctx.peer.name,
                &ctx.peer.platform,
                &route.kind,
                &route.addr,
                route.rtt_ms,
            );
        }
    } else if kind == "error" {
        runtime.push_history(RecentEntry {
            id: id.clone(),
            code: None,
            name: request.target.clone(),
            platform: ctx.peer.platform.clone(),
            route: "direct".into(),
            addr: Some(request.target.clone()),
            at: now_ms(),
            duration_ms: 0,
            status: "failed".into(),
            width: None,
            height: None,
        });
    }

    runtime.clear_controller(&id);
    {
        let mut guard = runtime.inner.controller.lock();
        let matches = guard
            .as_ref()
            .map(|handle| handle.id == id)
            .unwrap_or(false);
        if matches {
            *guard = None;
        }
    }
    runtime.emit_event(AppEventDto::Ended { reason, kind });
    runtime.emit_state();
}

async fn run_inner(
    runtime: &Runtime,
    request: &ConnectRequest,
    id: &str,
    cmd_rx: &mut mpsc::Receiver<ControllerCmd>,
    cancel: &CancellationToken,
    ctx: &mut Context,
) -> anyhow::Result<String> {
    let candidates = resolve_candidates(runtime, request);
    if candidates.is_empty() {
        anyhow::bail!("没有可用的地址。请确认对方在同一局域网，或直接输入 IP:端口");
    }
    runtime.update_controller_session(id, |session| {
        session.candidates = candidates.clone();
        session.phase = "resolving".into();
    });

    let identity = runtime.identity().clone();
    let mut join: JoinSet<(usize, Result<SecureConnection, String>, u32)> = JoinSet::new();
    let mut next = 0usize;
    let mut active = 0usize;
    while next < candidates.len() && active < 2 {
        spawn_attempt(&mut join, &candidates, next, identity.clone(), runtime, id);
        next += 1;
        active += 1;
    }

    let mut winner: Option<(usize, SecureConnection)> = None;
    while active > 0 || next < candidates.len() {
        let Some(joined) = join.join_next().await else {
            break;
        };
        active = active.saturating_sub(1);
        let (index, result, rtt) = joined.map_err(|err| anyhow::anyhow!("probe task: {err}"))?;
        match result {
            Ok(connection) => {
                runtime.update_controller_session(id, |session| {
                    session.phase = "connecting".into();
                    if let Some(candidate) = session.candidates.get_mut(index) {
                        candidate.state = "ok".into();
                        candidate.rtt_ms = Some(rtt);
                    }
                    for (i, candidate) in session.candidates.iter_mut().enumerate() {
                        if i != index && candidate.state != "failed" {
                            candidate.state = "skipped".into();
                        }
                    }
                });
                if let Some(candidate) = candidates.get(index) {
                    ctx.route = Some(RouteDto {
                        kind: candidate.kind.clone(),
                        label: candidate.label.clone(),
                        addr: candidate.addr.clone().unwrap_or_default(),
                        via: None,
                        rtt_ms: Some(rtt),
                    });
                }
                winner = Some((index, connection));
                break;
            }
            Err(err) => {
                tracing::debug!(candidate = index, %err, "path failed");
                runtime.update_controller_session(id, |session| {
                    if let Some(candidate) = session.candidates.get_mut(index) {
                        candidate.state = "failed".into();
                    }
                });
                if next < candidates.len() {
                    spawn_attempt(&mut join, &candidates, next, identity.clone(), runtime, id);
                    next += 1;
                    active += 1;
                }
            }
        }
    }
    join.abort_all();

    let Some((_, connection)) = winner else {
        anyhow::bail!("所有路径都不可达。请检查地址、防火墙或局域网");
    };
    let mut connection = connection;
    ctx.peer.code = crate::runtime::display_code(&connection.peer.device_id);
    ctx.peer.platform = connection.peer.platform.clone();
    ctx.peer.sas = Some(connection.peer.sas.clone());
    let sas = connection.peer.sas.clone();
    let host_platform = connection.peer.platform.clone();
    let host_pub_fingerprint = fingerprint(&connection.peer.device_pub);
    runtime.update_controller_session(id, |session| {
        session.phase = "authenticating".into();
        session.peer.code = ctx.peer.code.clone();
        session.peer.platform = ctx.peer.platform.clone();
        session.peer.sas = Some(sas.clone());
        session.route = ctx.route.clone();
    });

    let mut granted_view_only = request.view_only;
    let mut host_control_allowed = !request.view_only;
    let mut provided_password = request.password.clone();
    let mut last_error: Option<String> = None;
    let mut attempts = 0u32;
    let mut remember;
    let permission = if request.view_only { "view" } else { "control" };

    loop {
        attempts += 1;
        if attempts > 10 {
            anyhow::bail!("认证失败次数过多");
        }
        let (password, trust) = match provided_password.take() {
            Some(password) => (password, true),
            None => {
                runtime.emit_event(AppEventDto::PasswordRequired {
                    peer: ctx.peer.clone(),
                    sas: sas.clone(),
                    error: last_error.clone(),
                    attempts_left: Some(11 - attempts),
                });
                match wait_password(cmd_rx, cancel, Duration::from_secs(180)).await {
                    Some((password, remember)) => (password, remember),
                    None => anyhow::bail!("已取消连接"),
                }
            }
        };
        remember = trust;
        connection
            .writer
            .write_control(&protocol::control(pb::control::Msg::AuthReq(
                pb::AuthRequest {
                    password,
                    request_2fa: false,
                    totp: String::new(),
                    client_name: runtime.settings().device_name,
                    permission: permission.to_string(),
                },
            )))
            .await?;
        runtime.update_controller_session(id, |session| {
            session.phase = "awaiting-host".into();
        });

        let response = loop {
            tokio::select! {
                _ = cancel.cancelled() => anyhow::bail!("已取消连接"),
                control = connection.reader.read_control() => break control?,
                command = cmd_rx.recv() => {
                    match command {
                        Some(ControllerCmd::Disconnect) | None => anyhow::bail!("已取消连接"),
                        _ => {}
                    }
                }
            }
        };

        let Some(pb::control::Msg::AuthResp(response)) = response.msg else {
            anyhow::bail!("主机返回了意外的认证消息");
        };
        if !response.ok {
            last_error = Some(if response.error.is_empty() {
                "密码错误".into()
            } else {
                response.error
            });
            runtime.update_controller_session(id, |session| {
                session.phase = "authenticating".into();
                session.error = last_error.clone();
            });
            continue;
        }
        if response.permission == "view" {
            granted_view_only = true;
            host_control_allowed = false;
        } else if response.permission == "control" {
            host_control_allowed = true;
        }
        if let Some(peer) = response.peer {
            if !peer.name.trim().is_empty() {
                ctx.peer.name = peer.name;
            }
            if !peer.device_id.is_empty() {
                ctx.peer.code = crate::runtime::display_code(&peer.device_id);
            }
            if !peer.platform.is_empty() {
                ctx.peer.platform = peer.platform;
            }
            let displays: Vec<md_capture::DisplayInfo> = peer
                .displays
                .iter()
                .map(|display| md_capture::DisplayInfo {
                    id: display.id,
                    x: display.x,
                    y: display.y,
                    w: display.w,
                    h: display.h,
                    scale: display.scale,
                    name: display.name.clone(),
                    primary: false,
                    refresh_hz: display.refresh_hz,
                })
                .collect();
            runtime.update_controller_session(id, |session| {
                session.displays = displays;
                session.peer = ctx.peer.clone();
            });
        }
        break;
    }

    if remember {
        runtime.add_trusted_peer(
            ctx.peer.code.clone(),
            ctx.peer.name.clone(),
            host_platform,
            host_pub_fingerprint,
        );
    }

    let displays = runtime
        .inner
        .controller_session
        .lock()
        .as_ref()
        .map(|session| session.displays.clone())
        .unwrap_or_default();
    let display = displays
        .first()
        .cloned()
        .unwrap_or(md_capture::DisplayInfo {
            id: 0,
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            scale: 1.0,
            name: "显示器".into(),
            primary: true,
            refresh_hz: 0,
        });
    let settings = runtime.settings();
    let quality = quality_params(&settings.quality);
    let fps = effective_fps(&settings, display.refresh_hz);
    ctx.width = display.w;
    ctx.height = display.h;
    runtime.update_controller_session(id, |session| {
        session.phase = "connecting".into();
        session.display_id = display.id;
        session.view_only = granted_view_only;
        session.control_allowed = host_control_allowed;
        session.clipboard = runtime.settings().clipboard_default;
    });

    connection
        .writer
        .write_control(&protocol::control(pb::control::Msg::Start(
            pb::StartSession {
                display_id: display.id,
                codec: settings.codec.clone(),
                max_fps: fps,
                max_bitrate_kbps: quality.1,
                clipboard: true,
                audio: false,
                view_only: granted_view_only,
            },
        )))
        .await?;

    let accepted = loop {
        tokio::select! {
            _ = cancel.cancelled() => anyhow::bail!("已取消连接"),
            control = connection.reader.read_control() => break control?,
            command = cmd_rx.recv() => {
                if matches!(command, Some(ControllerCmd::Disconnect) | None) {
                    anyhow::bail!("已取消连接");
                }
            }
        }
    };
    let (accepted_codec, accepted_encoder) = match accepted.msg {
        Some(pb::control::Msg::Accepted(accepted)) => {
            let codec = if accepted.codec.eq_ignore_ascii_case("h265") {
                "h265".to_string()
            } else {
                "h264".to_string()
            };
            let encoder = if accepted.encoder.is_empty() {
                "cpu".to_string()
            } else {
                accepted.encoder
            };
            (codec, encoder)
        }
        Some(pb::control::Msg::Rejected(rejected)) => {
            anyhow::bail!("主机拒绝会话：{}", rejected.reason)
        }
        _ => anyhow::bail!("会话协商失败"),
    };
    ctx.codec = accepted_codec.clone();

    ctx.started_at = Some(now_ms());
    runtime.update_controller_session(id, |session| {
        session.phase = "connected".into();
        session.started_at = ctx.started_at;
        session.stats = Some(StatsDto {
            fps: 0.0,
            kbps: 0.0,
            rtt_ms: ctx.route.as_ref().and_then(|r| r.rtt_ms).unwrap_or(0),
            width: ctx.width,
            height: ctx.height,
            codec: if accepted_codec == "h265" {
                "H.265".into()
            } else {
                "H.264".into()
            },
            encoder: accepted_encoder.clone(),
            frames: 0,
        });
    });
    runtime.set_video_info(ctx.width, ctx.height, display.id, &ctx.codec);
    if let Some(route) = ctx.route.clone() {
        runtime.record_device(
            &ctx.peer.code,
            &ctx.peer.name,
            &ctx.peer.platform,
            &route.kind,
            &route.addr,
            route.rtt_ms,
        );
    }

    let mut view_only = granted_view_only;
    let mut clipboard_enabled = runtime.settings().clipboard_default;
    let mut last_clipboard = String::new();
    let mut clipboard_seq = 0u64;
    let mut mcp_pending: HashMap<String, oneshot::Sender<Result<serde_json::Value, String>>> =
        HashMap::new();
    let mut ping_tick = tokio::time::interval(Duration::from_secs(2));
    let mut stats_tick = tokio::time::interval(Duration::from_secs(1));
    let mut clipboard_tick = tokio::time::interval(Duration::from_millis(700));
    let mut frames_window = 0u64;
    let mut bytes_window = 0u64;
    let mut rtt_ms = ctx.route.as_ref().and_then(|r| r.rtt_ms).unwrap_or(0);
    // RTT must be measured with the local monotonic clock: the echoed
    // timestamp comes from the peer and its clock may be skewed.
    let mut pending_ping: Option<(u64, std::time::Instant)> = None;
    ping_tick.tick().await;

    let reason = loop {
        tokio::select! {
            _ = cancel.cancelled() => break "已断开连接".to_string(),
            _ = ping_tick.tick() => {
                let stamp = now_ms();
                pending_ping = Some((stamp, std::time::Instant::now()));
                if connection.writer.write_control(&protocol::ping(stamp)).await.is_err() {
                    break "连接已断开".to_string();
                }
            }
            _ = stats_tick.tick() => {
                let fps = frames_window as f64;
                let kbps = (bytes_window as f64 * 8.0) / 1000.0;
                frames_window = 0;
                bytes_window = 0;
                runtime.update_controller_session(id, |session| {
                    if let Some(stats) = session.stats.as_mut() {
                        stats.fps = fps;
                        stats.kbps = kbps;
                        stats.rtt_ms = rtt_ms;
                        stats.frames += fps as u64;
                    }
                });
            }
            _ = clipboard_tick.tick() => {
                if clipboard_enabled {
                    if let Ok(mut clipboard) = arboard::Clipboard::new() {
                        if let Ok(text) = clipboard.get_text() {
                            if !text.is_empty() && text != last_clipboard && text.len() <= 1_000_000 {
                                last_clipboard = text.clone();
                                clipboard_seq += 1;
                                let control = pb::Control {
                                    msg: Some(pb::control::Msg::Clipboard(pb::ClipboardData {
                                        mime: "text/plain".into(),
                                        data: text.into_bytes(),
                                        seq: clipboard_seq,
                                    })),
                                };
                                if connection.writer.write_control(&control).await.is_err() {
                                    break "连接已断开".to_string();
                                }
                            }
                        }
                    }
                }
            }
            command = cmd_rx.recv() => {
                match command {
                    Some(ControllerCmd::Pointer { x, y, display_id, buttons, wheel }) => {
                        if !view_only {
                            let control = pb::Control {
                                msg: Some(pb::control::Msg::Mouse(pb::MouseEvent {
                                    mask: buttons,
                                    x,
                                    y,
                                    modifiers: vec![],
                                    wheel,
                                })),
                            };
                            if connection.writer.write_control(&control).await.is_err() {
                                break "连接已断开".to_string();
                            }
                            let _ = display_id;
                        }
                    }
                    Some(ControllerCmd::Key { down, scancode, extended }) => {
                        if !view_only {
                            let control = pb::Control {
                                msg: Some(pb::control::Msg::Key(pb::KeyEvent {
                                    down,
                                    scancode,
                                    unicode: 0,
                                    key: String::new(),
                                    modifiers: vec![],
                                    mode: if extended { "scancode-ext".into() } else { "scancode".into() },
                                })),
                            };
                            if connection.writer.write_control(&control).await.is_err() {
                                break "连接已断开".to_string();
                            }
                        }
                    }
                    Some(ControllerCmd::Password { .. }) => {}
                    Some(ControllerCmd::ViewOnly(value)) => {
                        view_only = value;
                        runtime.update_controller_session(id, |session| {
                            session.view_only = value;
                        });
                    }
                    Some(ControllerCmd::Clipboard(value)) => {
                        clipboard_enabled = value;
                        runtime.update_controller_session(id, |session| {
                            session.clipboard = value;
                        });
                    }
                    Some(ControllerCmd::SelectDisplay(display_id)) => {
                        let selected = runtime
                            .inner
                            .controller_session
                            .lock()
                            .as_ref()
                            .and_then(|session| session.displays.iter().find(|d| d.id == display_id).cloned());
                        if let Some(selected) = selected {
                            let control = pb::Control {
                                msg: Some(pb::control::Msg::SelectDisplay(pb::SelectDisplay { display_id })),
                            };
                            if connection.writer.write_control(&control).await.is_err() {
                                break "连接已断开".to_string();
                            }
                            ctx.width = selected.w;
                            ctx.height = selected.h;
                            runtime.update_controller_session(id, |session| {
                                session.display_id = display_id;
                                if let Some(stats) = session.stats.as_mut() {
                                    stats.width = selected.w;
                                    stats.height = selected.h;
                                }
                            });
                            runtime.set_video_info(selected.w, selected.h, display_id, &ctx.codec);
                        }
                    }
                    Some(ControllerCmd::Quality(quality)) => {
                        let settings = runtime.settings();
                        let (_, bitrate) = quality_params(&quality);
                        let display_hz = runtime
                            .inner
                            .controller_session
                            .lock()
                            .as_ref()
                            .and_then(|session| {
                                session
                                    .displays
                                    .iter()
                                    .find(|display| display.id == session.display_id)
                                    .map(|display| display.refresh_hz)
                            })
                            .unwrap_or(0);
                        let fps = effective_fps(&settings, display_hz);
                        let control = pb::Control {
                            msg: Some(pb::control::Msg::Quality(pb::Quality {
                                fps,
                                bitrate_kbps: bitrate,
                                codec: ctx.codec.clone(),
                            })),
                        };
                        let _ = connection.writer.write_control(&control).await;
                    }
                    Some(ControllerCmd::McpCall { tool, args, reply }) => {
                        if view_only || !host_control_allowed {
                            let _ = reply.send(Err(
                                "主机只允许查看，远端 MCP 操作已拒绝".into()
                            ));
                            continue;
                        }
                        let request_id = uuid::Uuid::new_v4().to_string();
                        let args_json = args.to_string();
                        // A single oversized tool argument must not tear down
                        // the whole session: reject just this call.
                        if args_json.len() + tool.len() + 1024
                            > md_core::framing::MAX_FRAME_LEN
                        {
                            let _ = reply.send(Err(format!(
                                "MCP 调用参数过大（{} 字节），超过单帧上限",
                                args_json.len()
                            )));
                            continue;
                        }
                        let control = pb::Control {
                            msg: Some(pb::control::Msg::McpCall(pb::McpCall {
                                request_id: request_id.clone(),
                                tool,
                                args_json,
                            })),
                        };
                        if connection.writer.write_control(&control).await.is_err() {
                            let _ = reply.send(Err("连接已断开".into()));
                            break "连接已断开".to_string();
                        }
                        mcp_pending.insert(request_id, reply);
                    }
                    Some(ControllerCmd::Disconnect) | None => break "已断开连接".to_string(),
                }
            }
            frame = connection.reader.read_frame() => {
                let frame = match frame {
                    Ok(frame) => frame,
                    Err(err) => break format!("连接已断开：{err}"),
                };
                match frame.frame_type {
                    FrameType::Control => {
                        let Ok(control) = protocol::decode_control(&frame.payload) else { continue };
                        match control.msg {
                            Some(pb::control::Msg::Pong(pong)) => {
                                if let Some((stamp, sent_at)) = pending_ping.take() {
                                    if stamp == pong.t_ms {
                                        rtt_ms = sent_at
                                            .elapsed()
                                            .as_millis()
                                            .min(u32::MAX as u128)
                                            as u32;
                                    }
                                }
                            }
                            Some(pb::control::Msg::Ping(ping)) => {
                                let _ = connection.writer.write_control(&protocol::pong(ping.t_ms)).await;
                            }
                            Some(pb::control::Msg::Clipboard(data)) => {
                                if clipboard_enabled {
                                    if let Ok(text) = String::from_utf8(data.data) {
                                        if !text.is_empty() && text.len() <= 1_000_000 {
                                            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                                                let _ = clipboard.set_text(text.clone());
                                                last_clipboard = text;
                                            }
                                        }
                                    }
                                }
                            }
                            Some(pb::control::Msg::Displays(list)) => {
                                let displays: Vec<md_capture::DisplayInfo> = list
                                    .displays
                                    .iter()
                                    .map(|display| md_capture::DisplayInfo {
                                        id: display.id,
                                        x: display.x,
                                        y: display.y,
                                        w: display.w,
                                        h: display.h,
                                        scale: display.scale,
                                        name: display.name.clone(),
                                        primary: false,
                                        refresh_hz: display.refresh_hz,
                                    })
                                    .collect();
                                runtime.update_controller_session(id, |session| {
                                    session.displays = displays;
                                });
                            }
                            Some(pb::control::Msg::McpResult(result)) => {
                                if let Some(reply) = mcp_pending.remove(&result.request_id) {
                                    if result.ok {
                                        let value = serde_json::from_str(&result.payload_json)
                                            .unwrap_or(serde_json::Value::Null);
                                        let _ = reply.send(Ok(value));
                                    } else {
                                        let message = if result.error.is_empty() {
                                            "远端执行失败".to_string()
                                        } else {
                                            result.error
                                        };
                                        let _ = reply.send(Err(message));
                                    }
                                }
                            }
                            Some(pb::control::Msg::Bye(bye)) => {
                                break if bye.reason.is_empty() {
                                    "对方结束了会话".to_string()
                                } else {
                                    bye.reason
                                };
                            }
                            _ => {}
                        }
                    }
                    FrameType::Video => {
                        if frame.payload.len() < 16 {
                            continue;
                        }
                        let header = MediaHeader::decode(&frame.payload).ok();
                        if let Some(header) = header {
                            let len = header.payload_len as usize;
                            if frame.payload.len() < 16 + len {
                                continue;
                            }
                        }
                        frames_window += 1;
                        bytes_window += frame.payload.len() as u64;
                        runtime.inner.media.publish(frame.payload);
                    }
                    _ => {}
                }
            }
        }
    };

    let _ = connection
        .writer
        .write_control(&protocol::bye("控制端已断开"))
        .await;
    Ok(reason)
}

fn spawn_attempt(
    join: &mut JoinSet<(usize, Result<SecureConnection, String>, u32)>,
    candidates: &[CandidateDto],
    index: usize,
    identity: Arc<Identity>,
    runtime: &Runtime,
    id: &str,
) {
    let Some(candidate) = candidates.get(index) else {
        return;
    };
    let Some(addr) = candidate.addr.clone() else {
        return;
    };
    runtime.update_controller_session(id, |session| {
        if let Some(candidate) = session.candidates.get_mut(index) {
            candidate.state = "probing".into();
        }
    });
    join.spawn(async move {
        let started = Instant::now();
        let result = async {
            let stream = tokio::time::timeout(Duration::from_secs(3), TcpStream::connect(&addr))
                .await
                .map_err(|_| "TCP 连接超时".to_string())?
                .map_err(|err| format!("TCP 连接失败：{err}"))?;
            let connection = tokio::time::timeout(
                Duration::from_secs(10),
                client_handshake(stream, identity.as_ref()),
            )
            .await
            .map_err(|_| "握手超时".to_string())?
            .map_err(|err| format!("握手失败：{err}"))?;
            Ok(connection)
        }
        .await;
        (index, result, started.elapsed().as_millis() as u32)
    });
}

fn resolve_candidates(runtime: &Runtime, request: &ConnectRequest) -> Vec<CandidateDto> {
    let settings = runtime.settings();
    let target = request.target.trim();
    let address_like = target.contains(':') || target.contains('.') || target.starts_with('[');
    let mut candidates: Vec<CandidateDto> = Vec::new();

    if address_like {
        let kind = if target.starts_with('[') {
            "ipv6"
        } else {
            "direct"
        };
        candidates.push(CandidateDto::new(
            kind,
            if kind == "ipv6" {
                "IPv6 直连"
            } else {
                "直连"
            },
            Some(target.to_string()),
        ));
    } else {
        let code = normalize_code(target);
        let last_addr = {
            let state = runtime.inner.state.lock();
            state
                .devices
                .iter()
                .find(|device| normalize_code(&device.code) == code)
                .filter(|device| {
                    device
                        .last_seen_at
                        .map(|seen| now_ms().saturating_sub(seen) < 7 * 24 * 60 * 60 * 1000)
                        .unwrap_or(false)
                })
                .and_then(|device| device.last_addr.clone())
        };
        if let Some(addr) = last_addr {
            candidates.push(CandidateDto::new("cache", "最近地址", Some(addr)));
        }
        let lan = runtime
            .inner
            .discovery
            .lock()
            .as_ref()
            .map(|discovery| discovery.peers())
            .unwrap_or_default();
        for peer in lan {
            if normalize_code(&peer.code) == code
                && !candidates
                    .iter()
                    .any(|candidate| candidate.addr.as_deref() == Some(peer.addr.as_str()))
            {
                candidates.push(CandidateDto::new("lan", "局域网发现", Some(peer.addr)));
            }
        }
        if settings.underlays.easytier.enabled {
            let ip = device_code::easytier_ip_for_code(&code);
            if !settings.underlays.easytier.no_tun {
                candidates.push(CandidateDto::new(
                    "easytier",
                    "EasyTier",
                    Some(format!("{ip}:{}", settings.port)),
                ));
            } else {
                // no-TUN nodes cannot initiate overlay traffic. A port-forward
                // rule (tcp://127.0.0.1:port/<target virtual ip>:port) can
                // provide a local bootstrap path to the target.
                let dst_suffix = format!("{ip}:{}", settings.port);
                for line in settings
                    .underlays
                    .easytier
                    .port_forward
                    .split(['\n', ';'])
                    .map(str::trim)
                {
                    let Some((proto, rest)) = line.split_once("://") else {
                        continue;
                    };
                    let Some((bind, dst)) = rest.split_once('/') else {
                        continue;
                    };
                    if proto == "tcp" && dst == dst_suffix {
                        let addr = if bind.starts_with("0.0.0.0:") {
                            format!(
                                "127.0.0.1:{}",
                                bind.rsplit_once(':').map(|x| x.1).unwrap_or("0")
                            )
                        } else if bind.starts_with("[::]:") {
                            format!(
                                "[::1]:{}",
                                bind.rsplit_once(':').map(|x| x.1).unwrap_or("0")
                            )
                        } else {
                            bind.to_string()
                        };
                        candidates.push(CandidateDto::new(
                            "easytier",
                            "EasyTier 端口转发",
                            Some(addr),
                        ));
                    }
                }
            }
        }
        if settings.underlays.n2n.enabled {
            let ip = device_code::n2n_ip_for_code(&code);
            candidates.push(CandidateDto::new(
                "n2n",
                "N2N",
                Some(format!("{ip}:{}", settings.port)),
            ));
        }
    }

    if request.method != "auto" {
        candidates.retain(|candidate| candidate.kind == request.method);
    }
    candidates.dedup_by(|a, b| a.addr.is_some() && a.addr == b.addr);
    candidates
}

fn quality_params(quality: &str) -> (u32, u32) {
    match quality {
        "high" => (60, 8000),
        "balanced" => (60, 4000),
        "low" => (30, 1500),
        _ => (60, 4500),
    }
}

fn local_refresh_hz() -> u32 {
    md_capture::list_displays()
        .ok()
        .and_then(|displays| {
            displays
                .iter()
                .find(|display| display.primary)
                .or_else(|| displays.first())
                .map(|display| display.refresh_hz)
        })
        .filter(|hz| *hz > 0)
        .unwrap_or(60)
}

fn effective_fps(settings: &md_core::settings::Settings, remote_refresh: u32) -> u32 {
    compute_effective_fps(
        &settings.fps_mode,
        settings.max_fps,
        remote_refresh,
        local_refresh_hz(),
    )
}

fn compute_effective_fps(mode: &str, max_fps: u32, remote_refresh: u32, local_refresh: u32) -> u32 {
    let local = local_refresh.max(5);
    let remote = if remote_refresh > 0 {
        remote_refresh
    } else {
        local
    };
    let requested = if mode == "match" {
        remote.min(local)
    } else {
        max_fps.clamp(5, 360)
    };
    requested.min(remote.max(5)).min(local).clamp(5, 360)
}

async fn wait_password(
    cmd_rx: &mut mpsc::Receiver<ControllerCmd>,
    cancel: &CancellationToken,
    timeout: Duration,
) -> Option<(String, bool)> {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return None,
            _ = tokio::time::sleep_until(deadline) => return None,
            command = cmd_rx.recv() => {
                match command {
                    Some(ControllerCmd::Password { password, remember }) => return Some((password, remember)),
                    Some(ControllerCmd::Disconnect) | None => return None,
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::compute_effective_fps;

    #[test]
    fn refresh_matching_caps_at_the_slower_display() {
        assert_eq!(compute_effective_fps("match", 60, 144, 144), 144);
        assert_eq!(compute_effective_fps("match", 60, 300, 144), 144);
        assert_eq!(compute_effective_fps("match", 60, 144, 60), 60);
        assert_eq!(compute_effective_fps("fixed", 60, 144, 144), 60);
        assert_eq!(compute_effective_fps("fixed", 300, 144, 144), 144);
        assert_eq!(compute_effective_fps("fixed", 60, 0, 144), 60);
    }
}
