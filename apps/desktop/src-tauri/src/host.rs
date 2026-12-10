use crate::dto::{AppEventDto, HostAuthRequestDto, PeerDto, RouteDto, SessionDto};
use crate::runtime::Runtime;
use md_capture::{list_displays, DisplayInfo, ScreenCapturer};
use md_codec::h264_hw::H264HwEncoder;
use md_codec::{H264Encoder, HevcEncoder};
use md_core::crypto::verify_password;
use md_core::framing::{media_packet, MediaHeader, CODEC_H264, CODEC_H265, MEDIA_FLAG_KEYFRAME};
use md_core::pb;
use md_core::protocol;
use md_core::settings::RecentEntry;
use md_core::util::{fingerprint, now_ms, platform_name};
use md_input::InputInjector;
use md_transport::{host_handshake, SecureConnection};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot, Semaphore};
use tokio_util::sync::CancellationToken;

pub struct HostHandle {
    pub port: u16,
    pub cancel: CancellationToken,
    pub active: AtomicBool,
    pub pending: Mutex<HashMap<String, oneshot::Sender<HostDecision>>>,
    pub(crate) limiter: Mutex<HashMap<IpAddr, Attempt>>,
    pub session_cancel: Mutex<Option<CancellationToken>>,
}

pub struct HostDecision {
    pub approve: bool,
    pub permission: String,
}

struct ActiveGuard<'a>(&'a AtomicBool);

impl Drop for ActiveGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub(crate) struct Attempt {
    failures: u32,
    locked_until: Option<Instant>,
}

struct CaptureConfig {
    display_id: i32,
    fps: u32,
    bitrate_bps: u32,
    codec: String,
}

enum Outgoing {
    Video(OutFrame),
    Control(pb::Control),
}

/// Control messages must not block the session forever if the writer stalls.
async fn send_out(tx: &mpsc::Sender<Outgoing>, outgoing: Outgoing) -> bool {
    matches!(
        tokio::time::timeout(Duration::from_secs(5), tx.send(outgoing)).await,
        Ok(Ok(()))
    )
}

struct OutFrame {
    encoded: md_codec::EncodedFrame,
    display_id: i32,
    codec: u8,
}

enum ActiveEncoder {
    H264Gpu(Box<H264HwEncoder>),
    H264Cpu(Box<H264Encoder>),
    H265(Box<HevcEncoder>),
}

impl ActiveEncoder {
    fn new(codec: &str, bitrate: u32, fps: u32) -> Option<Self> {
        match codec {
            "h265" => HevcEncoder::new(bitrate, fps)
                .ok()
                .map(|e| Self::H265(Box::new(e))),
            _ => match H264HwEncoder::new(bitrate, fps) {
                Ok(encoder) => {
                    tracing::info!(encoder = encoder.name(), "hardware H.264 encoder selected");
                    Some(Self::H264Gpu(Box::new(encoder)))
                }
                Err(err) => {
                    tracing::warn!(%err, "hardware H.264 unavailable; using OpenH264");
                    H264Encoder::new(bitrate, fps)
                        .ok()
                        .map(|e| Self::H264Cpu(Box::new(e)))
                }
            },
        }
    }

    fn software_h264(bitrate: u32, fps: u32) -> Option<Self> {
        H264Encoder::new(bitrate, fps)
            .ok()
            .map(|e| Self::H264Cpu(Box::new(e)))
    }

    fn is_hardware(&self) -> bool {
        matches!(self, Self::H264Gpu(_))
    }

    fn encode(
        &mut self,
        bgra: &[u8],
        stride: usize,
        width: u32,
        height: u32,
        pts_ms: u32,
    ) -> Result<Option<md_codec::EncodedFrame>, md_codec::CodecError> {
        match self {
            Self::H264Gpu(encoder) => encoder.encode(bgra, stride, width, height, pts_ms),
            Self::H264Cpu(encoder) => encoder.encode(bgra, stride, width, height, pts_ms),
            Self::H265(encoder) => encoder.encode(bgra, stride, width, height, pts_ms),
        }
    }

    fn request_keyframe(&mut self) {
        match self {
            Self::H264Gpu(encoder) => encoder.request_keyframe(),
            Self::H264Cpu(encoder) => encoder.request_keyframe(),
            Self::H265(encoder) => encoder.request_keyframe(),
        }
    }
}

pub async fn start(runtime: Runtime, port: u16) -> anyhow::Result<Arc<HostHandle>> {
    let listener = TcpListener::bind(("0.0.0.0", port)).await?;
    let actual_port = listener.local_addr()?.port();
    let handle = Arc::new(HostHandle {
        port: actual_port,
        cancel: CancellationToken::new(),
        active: AtomicBool::new(false),
        pending: Mutex::new(HashMap::new()),
        limiter: Mutex::new(HashMap::new()),
        session_cancel: Mutex::new(None),
    });
    let accept_handle = handle.clone();
    let accept_runtime = runtime.clone();
    tokio::spawn(async move {
        let semaphore = Arc::new(Semaphore::new(8));
        loop {
            tokio::select! {
                _ = accept_handle.cancel.cancelled() => break,
                accepted = listener.accept() => {
                    let Ok((stream, addr)) = accepted else { continue };
                    let Ok(permit) = semaphore.clone().try_acquire_owned() else {
                        tracing::warn!(%addr, "too many concurrent handshakes");
                        continue;
                    };
                    let runtime = accept_runtime.clone();
                    let host = accept_handle.clone();
                    tokio::spawn(async move {
                        let _permit = permit;
                        if let Err(err) = handle_connection(runtime, host, stream, addr).await {
                            tracing::debug!(%addr, %err, "host connection ended");
                        }
                    });
                }
            }
        }
    });
    Ok(handle)
}

fn lock_remaining(host: &HostHandle, ip: IpAddr) -> Option<u64> {
    let map = host.limiter.lock();
    let attempt = map.get(&ip)?;
    let until = attempt.locked_until?;
    let now = Instant::now();
    if until > now {
        Some((until - now).as_secs() + 1)
    } else {
        None
    }
}

fn record_failure(host: &HostHandle, ip: IpAddr) -> u32 {
    let mut map = host.limiter.lock();
    let attempt = map.entry(ip).or_insert(Attempt {
        failures: 0,
        locked_until: None,
    });
    attempt.failures += 1;
    if attempt.failures >= 5 {
        attempt.failures = 0;
        attempt.locked_until = Some(Instant::now() + Duration::from_secs(600));
        0
    } else {
        5 - attempt.failures
    }
}

fn clear_failures(host: &HostHandle, ip: IpAddr) {
    host.limiter.lock().remove(&ip);
}

async fn send_auth(
    writer: &mut md_transport::SecureWriter,
    ok: bool,
    error: &str,
    peer: Option<pb::PeerInfo>,
    permission: &str,
) -> anyhow::Result<()> {
    writer
        .write_control(&protocol::control(pb::control::Msg::AuthResp(
            pb::AuthResponse {
                ok,
                error: error.to_string(),
                need_2fa: false,
                peer,
                permission: permission.to_string(),
            },
        )))
        .await?;
    Ok(())
}

async fn handle_connection(
    runtime: Runtime,
    host: Arc<HostHandle>,
    stream: TcpStream,
    addr: SocketAddr,
) -> anyhow::Result<()> {
    if runtime.inner.controller_session.lock().is_some()
        || runtime.inner.host_session.lock().is_some()
    {
        tracing::info!(%addr, "busy, rejecting incoming connection");
        return Ok(());
    }
    if host.active.swap(true, Ordering::SeqCst) {
        tracing::info!(%addr, "another incoming session is active");
        return Ok(());
    }
    let _active_guard = ActiveGuard(&host.active);

    let mut conn = tokio::time::timeout(
        Duration::from_secs(10),
        host_handshake(stream, runtime.identity().as_ref()),
    )
    .await
    .map_err(|_| anyhow::anyhow!("handshake timeout"))??;

    let peer_ip = addr.ip();
    let mut client_name = conn.peer.device_id.clone();
    let mut permission = "control".to_string();
    let mut authenticated = false;

    for _ in 0..5 {
        if let Some(secs) = lock_remaining(&host, peer_ip) {
            let _ = send_auth(
                &mut conn.writer,
                false,
                &format!("尝试次数过多，请 {secs} 秒后再试"),
                None,
                "",
            )
            .await;
            return Ok(());
        }
        let control = tokio::time::timeout(Duration::from_secs(60), conn.reader.read_control())
            .await
            .map_err(|_| anyhow::anyhow!("auth timeout"))??;
        let Some(pb::control::Msg::AuthReq(req)) = control.msg else {
            return Ok(());
        };
        if !req.client_name.trim().is_empty() {
            client_name = req.client_name.trim().to_string();
        }
        let password_hash = runtime.inner.state.lock().password_hash.clone();
        let Some(hash) = password_hash else {
            let _ = send_auth(&mut conn.writer, false, "主机尚未设置连接密码", None, "").await;
            return Ok(());
        };
        if !verify_password(&req.password, &hash) {
            let left = record_failure(&host, peer_ip);
            let message = if left == 0 {
                "密码错误，已锁定 10 分钟".to_string()
            } else {
                format!("密码错误，还可尝试 {left} 次")
            };
            let _ = send_auth(&mut conn.writer, false, &message, None, "").await;
            continue;
        }

        // Password correct: the local operator decides whether to accept.
        let request_id = uuid::Uuid::new_v4().to_string();
        let (tx, rx) = oneshot::channel();
        host.pending.lock().insert(request_id.clone(), tx);
        let requested = if req.permission == "view" {
            "view"
        } else {
            "control"
        };
        runtime.emit_event(AppEventDto::HostAuth {
            request: HostAuthRequestDto {
                id: request_id.clone(),
                peer: PeerDto {
                    code: conn.peer.device_id.clone(),
                    name: client_name.clone(),
                    platform: conn.peer.platform.clone(),
                    sas: Some(conn.peer.sas.clone()),
                },
                sas: conn.peer.sas.clone(),
                permission: requested.to_string(),
                address: addr.to_string(),
            },
        });
        let decision = tokio::time::timeout(Duration::from_secs(60), rx)
            .await
            .ok()
            .and_then(|result| result.ok());
        host.pending.lock().remove(&request_id);
        match decision {
            Some(decision) if decision.approve => {
                clear_failures(&host, peer_ip);
                permission = if decision.permission == "view" {
                    "view".into()
                } else {
                    "control".into()
                };
                authenticated = true;
                break;
            }
            Some(_) => {
                let _ = send_auth(&mut conn.writer, false, "主机已拒绝连接", None, "").await;
                return Ok(());
            }
            None => {
                let _ = send_auth(&mut conn.writer, false, "主机未在 60 秒内确认", None, "").await;
                return Ok(());
            }
        }
    }

    if !authenticated {
        let _ = send_auth(&mut conn.writer, false, "认证失败次数过多", None, "").await;
        return Ok(());
    }

    let displays = list_displays().unwrap_or_default();
    let settings = runtime.settings();
    let peer_info = pb::PeerInfo {
        device_id: runtime.identity().formatted_code(),
        name: settings.device_name.clone(),
        platform: platform_name().to_string(),
        displays: displays.iter().map(to_pb_display).collect(),
        audio: false,
        file: false,
        clipboard: true,
    };
    send_auth(&mut conn.writer, true, "", Some(peer_info), &permission).await?;

    let start_control = tokio::time::timeout(Duration::from_secs(30), conn.reader.read_control())
        .await
        .map_err(|_| anyhow::anyhow!("start session timeout"))??;
    let Some(pb::control::Msg::Start(start)) = start_control.msg else {
        let _ = conn
            .writer
            .write_control(&protocol::control(pb::control::Msg::Rejected(
                pb::SessionRejected {
                    reason: "expected StartSession".into(),
                },
            )))
            .await;
        return Ok(());
    };

    let display = displays
        .iter()
        .find(|display| display.id == start.display_id)
        .or_else(|| displays.iter().find(|display| display.primary))
        .or_else(|| displays.first())
        .cloned();
    let Some(display) = display else {
        let _ = conn
            .writer
            .write_control(&protocol::control(pb::control::Msg::Rejected(
                pb::SessionRejected {
                    reason: "没有可用的显示器".into(),
                },
            )))
            .await;
        return Ok(());
    };

    let fps = start.max_fps.clamp(5, 360).max(10);
    let bitrate_kbps = start.max_bitrate_kbps.clamp(300, 20_000);
    let codec = if start.codec == "h265" && md_codec::hevc::available() {
        "h265"
    } else {
        "h264"
    };
    tracing::info!(fps, codec, bitrate_kbps, requested = %start.codec, "session stream negotiated");
    conn.writer
        .write_control(&protocol::control(pb::control::Msg::Accepted(
            pb::SessionAccepted {
                codec: codec.to_string(),
                fps,
                bitrate_kbps,
                encoder: if codec == "h264" && md_codec::h264_hw::available() {
                    "gpu".into()
                } else {
                    "cpu".into()
                },
            },
        )))
        .await?;

    let session_id = uuid::Uuid::new_v4().to_string();
    let started_at = now_ms();
    let route_kind = if peer_ip.is_loopback() || is_private(peer_ip) {
        "lan"
    } else {
        "direct"
    };
    let session = SessionDto {
        id: session_id.clone(),
        phase: "connected".into(),
        direction: "incoming".into(),
        peer: PeerDto {
            code: crate::runtime::display_code(&conn.peer.device_id),
            name: client_name.clone(),
            platform: conn.peer.platform.clone(),
            sas: Some(conn.peer.sas.clone()),
        },
        route: Some(RouteDto {
            kind: route_kind.into(),
            label: if route_kind == "lan" {
                "局域网".into()
            } else {
                "直连".into()
            },
            addr: addr.to_string(),
            via: None,
            rtt_ms: None,
        }),
        candidates: vec![],
        stats: None,
        view_only: permission == "view",
        control_allowed: permission == "control",
        clipboard: start.clipboard,
        displays: displays.clone(),
        display_id: display.id,
        started_at: Some(started_at),
        error: None,
    };
    *runtime.inner.host_session.lock() = Some(session);
    runtime.emit_state();
    runtime.add_trusted_peer(
        crate::runtime::display_code(&conn.peer.device_id),
        client_name.clone(),
        conn.peer.platform.clone(),
        fingerprint(&conn.peer.device_pub),
    );

    let peer_code = crate::runtime::display_code(&conn.peer.device_id);
    let peer_platform = conn.peer.platform.clone();
    let result = run_session(
        runtime.clone(),
        conn,
        SessionRun {
            session_id: session_id.clone(),
            display: display.clone(),
            displays: displays.clone(),
            fps,
            bitrate_bps: bitrate_kbps * 1000,
            view_only: permission == "view",
            clipboard: start.clipboard,
            codec: codec.to_string(),
            host: host.clone(),
        },
    )
    .await;

    let (reason, kind) = match result {
        Ok(reason) => (reason, "remote".to_string()),
        Err(err) => (err.to_string(), "error".to_string()),
    };

    let duration = now_ms().saturating_sub(started_at);
    runtime.push_history(RecentEntry {
        id: session_id.clone(),
        code: Some(peer_code.clone()),
        name: client_name.clone(),
        platform: peer_platform.clone(),
        route: route_kind.into(),
        addr: Some(addr.to_string()),
        at: started_at,
        duration_ms: duration,
        status: if kind == "error" {
            "failed".into()
        } else {
            "ok".into()
        },
        width: Some(display.w),
        height: Some(display.h),
    });
    runtime.record_device(
        &peer_code,
        &client_name,
        &peer_platform,
        route_kind,
        &addr.to_string(),
        None,
    );
    runtime.clear_host_session(&session_id);
    *host.session_cancel.lock() = None;
    runtime.emit_event(AppEventDto::Ended {
        reason: if reason.is_empty() {
            "远程会话已结束".into()
        } else {
            reason
        },
        kind,
    });
    Ok(())
}

struct SessionRun {
    session_id: String,
    display: DisplayInfo,
    displays: Vec<DisplayInfo>,
    fps: u32,
    bitrate_bps: u32,
    view_only: bool,
    clipboard: bool,
    codec: String,
    host: Arc<HostHandle>,
}

async fn run_session(
    runtime: Runtime,
    conn: SecureConnection,
    run: SessionRun,
) -> anyhow::Result<String> {
    let SecureConnection {
        mut reader,
        writer,
        peer: _,
    } = conn;
    let cancel = CancellationToken::new();
    *run.host.session_cancel.lock() = Some(cancel.clone());

    let capture_cancel = Arc::new(AtomicBool::new(false));
    let config = Arc::new(Mutex::new(CaptureConfig {
        display_id: run.display.id,
        fps: run.fps,
        bitrate_bps: run.bitrate_bps,
        codec: run.codec.clone(),
    }));
    let shared_display = Arc::new(Mutex::new(run.display.clone()));
    // Bounded: a slow/stalled socket must apply backpressure instead of
    // growing an unbounded queue in memory.
    let (tx, mut rx) = mpsc::channel::<Outgoing>(8);

    // Encoder/capture thread.
    {
        let tx = tx.clone();
        let config = config.clone();
        let shared_display = shared_display.clone();
        let capture_cancel = capture_cancel.clone();
        std::thread::spawn(move || capture_worker(config, shared_display, tx, capture_cancel));
    }

    // Writer task: all outgoing frames and control messages funnel here.
    let writer_task = tokio::spawn(async move {
        let mut writer = writer;
        while let Some(outgoing) = rx.recv().await {
            let result = match outgoing {
                Outgoing::Video(frame) => {
                    let header = MediaHeader {
                        codec: frame.codec,
                        flags: if frame.encoded.keyframe {
                            MEDIA_FLAG_KEYFRAME
                        } else {
                            0
                        },
                        display_id: frame.display_id.clamp(0, u16::MAX as i32) as u16,
                        pts_ms: frame.encoded.pts_ms,
                        payload_len: frame.encoded.data.len() as u32,
                    };
                    let packet = media_packet(header, &frame.encoded.data);
                    writer.write_video(&packet).await
                }
                Outgoing::Control(control) => writer.write_control(&control).await,
            };
            if result.is_err() {
                break;
            }
        }
    });

    let mut injector = InputInjector::new();
    let mut ping = tokio::time::interval(Duration::from_secs(5));
    let mut clipboard_tick = tokio::time::interval(Duration::from_millis(700));
    let mut last_clipboard = String::new();
    let mut clipboard_seq = 0u64;
    #[allow(unused_assignments)]
    let mut reason = String::new();

    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                reason = "主机结束了会话".into();
                break;
            }
            _ = ping.tick() => {
                if !send_out(&tx, Outgoing::Control(protocol::ping(now_ms()))).await {
                    reason = "会话已关闭".into();
                    break;
                }
            }
            _ = clipboard_tick.tick() => {
                if run.clipboard {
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
                                let _ = send_out(&tx, Outgoing::Control(control)).await;
                            }
                        }
                    }
                }
            }
            frame = reader.read_frame() => {
                let frame = match frame {
                    Ok(frame) => frame,
                    Err(err) => {
                        reason = format!("连接已断开：{err}");
                        break;
                    }
                };
                if frame.frame_type != md_core::framing::FrameType::Control { continue; }
                let control = match protocol::decode_control(&frame.payload) {
                    Ok(control) => control,
                    Err(_) => continue,
                };
                match control.msg {
                    Some(pb::control::Msg::Mouse(mouse)) => {
                        if !run.view_only {
                            let display = shared_display.lock().clone();
                            let _ = injector.mouse(&display, mouse.x, mouse.y, mouse.mask, mouse.wheel);
                        }
                    }
                    Some(pb::control::Msg::Key(key)) => {
                        if !run.view_only {
                            let extended = key.mode == "scancode-ext" || is_extended_scancode(key.scancode);
                            let _ = injector.key(key.down, key.scancode, extended);
                        }
                    }
                    Some(pb::control::Msg::Clipboard(data)) => {
                        if run.clipboard {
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
                    Some(pb::control::Msg::SelectDisplay(select)) => {
                        if !run
                            .displays
                            .iter()
                            .any(|display| display.id == select.display_id)
                        {
                            tracing::warn!(
                                display = select.display_id,
                                "controller selected an unknown display"
                            );
                        } else if config.lock().display_id != select.display_id {
                            config.lock().display_id = select.display_id;
                            runtime.update_host_session(&run.session_id, |session| {
                                session.display_id = select.display_id;
                            });
                        }
                    }
                    Some(pb::control::Msg::Quality(quality)) => {
                        if quality.bitrate_kbps > 0 {
                            config.lock().bitrate_bps = quality.bitrate_kbps.clamp(300, 20_000) * 1000;
                        }
                        if quality.fps > 0 {
                            config.lock().fps = quality.fps.clamp(5, 60);
                        }
                    }
                    Some(pb::control::Msg::Ping(ping)) => {
                        let _ = send_out(&tx, Outgoing::Control(protocol::pong(ping.t_ms))).await;
                    }
                    Some(pb::control::Msg::Pong(_)) => {}
                    Some(pb::control::Msg::McpCall(call)) => {
                        let settings = runtime.settings();
                        let tx = tx.clone();
                        let runtime = runtime.clone();
                        let request_id = call.request_id.clone();
                        if !settings.mcp_allow_remote {
                            let result = pb::McpResult {
                                request_id,
                                ok: false,
                                payload_json: String::new(),
                                error: "主机未允许远程 AI 调用（设置 → AI 接入）".into(),
                            };
                            let _ = send_out(
                                &tx,
                                Outgoing::Control(protocol::control(pb::control::Msg::McpResult(
                                    result,
                                ))),
                            )
                            .await;
                        } else {
                            let tool = call.tool.clone();
                            let mut args = serde_json::from_str(&call.args_json)
                                .unwrap_or(serde_json::Value::Null);
                            if let serde_json::Value::Object(map) = &mut args {
                                map.remove("target");
                            }
                            let policy = crate::mcp_server::policy_from_settings(&settings, run.view_only);
                            let app = serde_json::json!({
                                "role": "host",
                                "session": {
                                    "id": run.session_id.clone(),
                                    "direction": "incoming",
                                    "viewOnly": run.view_only,
                                }
                            });
                            tokio::spawn(async move {
                                let started = std::time::Instant::now();
                                let ctx = md_mcp::ToolContext::new(policy, app);
                                let outcome = md_mcp::execute(&tool, &args, &ctx).await;
                                let payload = serde_json::to_string(&outcome)
                                    .unwrap_or_else(|_| "{}".into());
                                // Never copy file contents into the audit feed;
                                // only structural fields (path/bytes/exit code)
                                // are summarised.
                                let summary = crate::mcp_server::audit_summary(
                                    &serde_json::to_value(&outcome)
                                        .unwrap_or(serde_json::Value::Null),
                                );
                                runtime.push_mcp_audit(crate::dto::McpAuditDto {
                                    id: request_id.clone(),
                                    at: now_ms(),
                                    tool: tool.clone(),
                                    target: "remote".into(),
                                    ok: !outcome.is_error,
                                    duration_ms: started.elapsed().as_millis() as u64,
                                    summary: summary.chars().take(240).collect(),
                                });
                                let result = pb::McpResult {
                                    request_id,
                                    ok: !outcome.is_error,
                                    payload_json: payload,
                                    error: if outcome.is_error {
                                        summary
                                    } else {
                                        String::new()
                                    },
                                };
                                let _ = send_out(
                                    &tx,
                                    Outgoing::Control(protocol::control(
                                        pb::control::Msg::McpResult(result),
                                    )),
                                )
                                .await;
                            });
                        }
                    }
                    Some(pb::control::Msg::Bye(bye)) => {
                        reason = if bye.reason.is_empty() { "对方断开了连接".into() } else { bye.reason };
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    injector.reset();
    capture_cancel.store(true, Ordering::Relaxed);
    let _ = send_out(&tx, Outgoing::Control(protocol::bye("主机已结束会话"))).await;
    tokio::time::sleep(Duration::from_millis(60)).await;
    writer_task.abort();
    runtime.clear_host_session(&run.session_id);
    *run.host.session_cancel.lock() = None;
    tracing::info!(session = %run.session_id, %reason, "host session ended");
    Ok(reason)
}

fn capture_worker(
    config: Arc<Mutex<CaptureConfig>>,
    shared_display: Arc<Mutex<DisplayInfo>>,
    tx: mpsc::Sender<Outgoing>,
    cancel: Arc<AtomicBool>,
) {
    let mut display_id = config.lock().display_id;
    let mut capturer = match ScreenCapturer::new(display_id) {
        Ok(capturer) => capturer,
        Err(err) => {
            tracing::warn!(%err, "capture init failed");
            return;
        }
    };
    *shared_display.lock() = capturer.display().clone();
    let (mut fps, mut bitrate, mut codec) = {
        let config = config.lock();
        (
            config.fps.max(5),
            config.bitrate_bps.max(300_000),
            config.codec.clone(),
        )
    };
    let mut encoder = match ActiveEncoder::new(&codec, bitrate, fps) {
        Some(encoder) => encoder,
        None => {
            tracing::warn!("encoder init failed");
            return;
        }
    };
    let mut last_sent = Instant::now() - Duration::from_millis(1000);
    let mut errors = 0u32;

    while !cancel.load(Ordering::Relaxed) {
        let (want_display, want_fps, want_bitrate, want_codec) = {
            let config = config.lock();
            (
                config.display_id,
                config.fps.max(5),
                config.bitrate_bps.max(300_000),
                config.codec.clone(),
            )
        };
        if want_display != display_id {
            match ScreenCapturer::new(want_display) {
                Ok(new_capturer) => {
                    capturer = new_capturer;
                    display_id = want_display;
                    *shared_display.lock() = capturer.display().clone();
                    match ActiveEncoder::new(&want_codec, want_bitrate, want_fps) {
                        Some(mut new_encoder) => {
                            new_encoder.request_keyframe();
                            encoder = new_encoder;
                            fps = want_fps;
                            bitrate = want_bitrate;
                            codec = want_codec.clone();
                        }
                        None => tracing::warn!("encoder reinit failed"),
                    }
                }
                Err(err) => {
                    tracing::warn!(%err, "display switch failed");
                    config.lock().display_id = display_id;
                }
            }
        }
        if want_fps != fps || want_bitrate != bitrate || want_codec != codec {
            match ActiveEncoder::new(&want_codec, want_bitrate, want_fps) {
                Some(mut new_encoder) => {
                    new_encoder.request_keyframe();
                    encoder = new_encoder;
                    fps = want_fps;
                    bitrate = want_bitrate;
                    codec = want_codec;
                }
                None => tracing::warn!("encoder reconfig failed"),
            }
        }

        let interval = Duration::from_millis((1000 / fps.max(1)) as u64);
        let elapsed = last_sent.elapsed();
        if elapsed < interval {
            std::thread::sleep(interval - elapsed);
        }

        match capturer.capture() {
            Ok(Some(frame)) => {
                match encoder.encode(
                    &frame.bgra,
                    frame.stride,
                    frame.width,
                    frame.height,
                    frame.pts_ms,
                ) {
                    Ok(Some(encoded)) => {
                        match tx.try_send(Outgoing::Video(OutFrame {
                            encoded,
                            display_id,
                            codec: if codec == "h265" {
                                CODEC_H265
                            } else {
                                CODEC_H264
                            },
                        })) {
                            Ok(()) => {}
                            // Slow link: drop this frame rather than buffer
                            // frames without bound.
                            Err(mpsc::error::TrySendError::Full(_)) => continue,
                            Err(mpsc::error::TrySendError::Closed(_)) => break,
                        }
                        last_sent = Instant::now();
                        errors = 0;
                    }
                    Ok(None) => std::thread::sleep(Duration::from_millis(1)),
                    Err(err) => {
                        tracing::warn!(%err, "encode failed");
                        if encoder.is_hardware() {
                            if let Some(software) = ActiveEncoder::software_h264(bitrate, fps) {
                                tracing::warn!(
                                    "hardware H.264 encoder failed; fallback to OpenH264"
                                );
                                encoder = software;
                                errors = 0;
                            }
                        }
                    }
                }
            }
            Ok(None) => {}
            Err(err) => {
                errors += 1;
                tracing::warn!(%err, "capture error");
                if errors >= 3 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(300));
            }
        }
    }
}

fn to_pb_display(display: &DisplayInfo) -> pb::Display {
    pb::Display {
        id: display.id,
        x: display.x,
        y: display.y,
        w: display.w,
        h: display.h,
        scale: display.scale,
        name: display.name.clone(),
        refresh_hz: display.refresh_hz,
    }
}

fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_unique_local() || v6.is_unicast_link_local(),
    }
}

fn is_extended_scancode(scancode: u32) -> bool {
    matches!(
        scancode,
        0x1c | 0x1d
            | 0x35
            | 0x37
            | 0x38
            | 0x47
            | 0x48
            | 0x49
            | 0x4b
            | 0x4d
            | 0x4f
            | 0x50
            | 0x51
            | 0x52
            | 0x53
            | 0x5b
            | 0x5c
            | 0x5d
    ) && scancode != 0x1c // plain Enter is extended only when mode says so
}
