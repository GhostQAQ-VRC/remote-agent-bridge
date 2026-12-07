use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use md_core::identity::Identity;
use md_core::pb;
use md_core::protocol;
use md_core::settings::data_dir;
use md_core::util::{now_ms, platform_name};
use md_transport::{client_handshake, host_handshake};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};

#[derive(Parser)]
#[command(
    name = "md-cli",
    about = "MeshDesk headless host/controller for tests and diagnostics"
)]
struct Cli {
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Listen for a controller and answer protocol messages.
    Host {
        #[arg(long, default_value_t = 21118)]
        port: u16,
        #[arg(long)]
        password: String,
        #[arg(long, default_value = "0.0.0.0")]
        bind: String,
    },
    /// Connect to a host and measure round-trip latency.
    Connect {
        /// host:port or [v6]:port
        addr: String,
        #[arg(long)]
        password: String,
        #[arg(long, default_value_t = 3)]
        seconds: u64,
    },
    /// Run an in-process loopback handshake, auth and ping test.
    Selfcheck,
    /// Capture and encode a few frames to verify DXGI/OpenH264 on this machine.
    ProbeCapture {
        #[arg(long, default_value_t = 0)]
        display: i32,
        #[arg(long, default_value_t = 40)]
        frames: u32,
        /// Write the first captured frame as a BMP for inspection.
        #[arg(long)]
        save: Option<PathBuf>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();
    let cli = Cli::parse();
    let dir = cli.data_dir.unwrap_or_else(data_dir);
    std::fs::create_dir_all(&dir)?;
    let identity = Arc::new(Identity::load_or_create(&dir)?);
    tracing::info!(code = %identity.formatted_code(), "identity loaded");

    match cli.command {
        Command::Host {
            port,
            password,
            bind,
        } => run_host(identity, &bind, port, password).await,
        Command::Connect {
            addr,
            password,
            seconds,
        } => run_connect(identity, &addr, &password, seconds).await,
        Command::Selfcheck => selfcheck(identity).await,
        Command::ProbeCapture {
            display,
            frames,
            save,
        } => probe_capture(display, frames, save).await,
    }
}

async fn run_host(identity: Arc<Identity>, bind: &str, port: u16, password: String) -> Result<()> {
    let listener = TcpListener::bind((bind, port))
        .await
        .with_context(|| format!("bind {bind}:{port}"))?;
    println!("MeshDesk CLI host");
    println!("  device code : {}", identity.formatted_code());
    println!("  listening   : {bind}:{port}");
    println!("  platform    : {}", platform_name());
    loop {
        let (stream, addr) = listener.accept().await?;
        let identity = identity.clone();
        let password = password.clone();
        tokio::spawn(async move {
            if let Err(err) = handle_host_connection(stream, identity, &password).await {
                eprintln!("connection from {addr} ended: {err:#}");
            }
        });
    }
}

async fn handle_host_connection(
    stream: TcpStream,
    identity: Arc<Identity>,
    password: &str,
) -> Result<()> {
    let mut conn = tokio::time::timeout(Duration::from_secs(10), host_handshake(stream, &identity))
        .await
        .context("handshake timeout")??;
    println!(
        "peer {} ({}) sas {}",
        conn.peer.device_id, conn.peer.platform, conn.peer.sas
    );
    let control = tokio::time::timeout(Duration::from_secs(30), conn.reader.read_control())
        .await
        .context("auth timeout")??;
    let pb::control::Msg::AuthReq(req) = control
        .msg
        .ok_or_else(|| anyhow::anyhow!("empty auth message"))?
    else {
        bail!("expected AuthRequest");
    };
    let ok = req.password == password;
    let response = pb::AuthResponse {
        ok,
        error: if ok {
            String::new()
        } else {
            "invalid password".into()
        },
        need_2fa: false,
        permission: if ok { "control".into() } else { String::new() },
        peer: Some(pb::PeerInfo {
            device_id: identity.code.clone(),
            name: "md-cli host".into(),
            platform: platform_name().into(),
            displays: vec![],
            audio: false,
            file: false,
            clipboard: true,
        }),
    };
    conn.writer
        .write_control(&protocol::control(pb::control::Msg::AuthResp(response)))
        .await?;
    if !ok {
        return Ok(());
    }
    println!("authenticated controller; echo mode");
    loop {
        let control = match conn.reader.read_control().await {
            Ok(c) => c,
            Err(err) => {
                println!("peer disconnected: {err}");
                return Ok(());
            }
        };
        match control.msg {
            Some(pb::control::Msg::Ping(ping)) => {
                conn.writer
                    .write_control(&protocol::pong(ping.t_ms))
                    .await?;
            }
            Some(pb::control::Msg::Bye(bye)) => {
                println!("bye: {}", bye.reason);
                return Ok(());
            }
            Some(other) => println!("message: {}", message_name(&other)),
            None => {}
        }
    }
}

async fn run_connect(
    identity: Arc<Identity>,
    addr: &str,
    password: &str,
    seconds: u64,
) -> Result<()> {
    let stream = TcpStream::connect(addr)
        .await
        .with_context(|| format!("connect {addr}"))?;
    let mut conn =
        tokio::time::timeout(Duration::from_secs(10), client_handshake(stream, &identity))
            .await
            .context("handshake timeout")??;
    println!(
        "host {} ({}) sas {}",
        conn.peer.device_id, conn.peer.platform, conn.peer.sas
    );
    conn.writer
        .write_control(&protocol::control(pb::control::Msg::AuthReq(
            pb::AuthRequest {
                password: password.to_string(),
                request_2fa: false,
                totp: String::new(),
                client_name: "md-cli".into(),
                permission: "control".into(),
            },
        )))
        .await?;
    let auth = tokio::time::timeout(Duration::from_secs(30), conn.reader.read_control())
        .await
        .context("auth timeout")??;
    match auth.msg {
        Some(pb::control::Msg::AuthResp(resp)) if resp.ok => {
            let peer = resp.peer.unwrap_or_default();
            println!("authenticated: {} ({})", peer.name, peer.platform);
        }
        Some(pb::control::Msg::AuthResp(resp)) => bail!("auth failed: {}", resp.error),
        _ => bail!("unexpected auth reply"),
    }

    let deadline = tokio::time::Instant::now() + Duration::from_secs(seconds);
    let mut ticker = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(deadline) => break,
            _ = ticker.tick() => {
                conn.writer.write_control(&protocol::ping(now_ms())).await?;
            }
            control = conn.reader.read_control() => {
                match control?.msg {
                    Some(pb::control::Msg::Pong(pong)) => {
                        let rtt = now_ms().saturating_sub(pong.t_ms);
                        println!("pong: {rtt} ms");
                    }
                    Some(pb::control::Msg::Bye(bye)) => {
                        println!("host closed: {}", bye.reason);
                        break;
                    }
                    Some(other) => println!("message: {}", message_name(&other)),
                    None => {}
                }
            }
            _ = tokio::signal::ctrl_c() => break,
        }
    }
    let _ = conn
        .writer
        .write_control(&protocol::bye("cli disconnect"))
        .await;
    Ok(())
}

async fn selfcheck(identity: Arc<Identity>) -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let host_identity = identity.clone();
    let host_task = tokio::spawn(async move {
        match listener.accept().await {
            Ok((stream, _)) => {
                if let Err(err) = handle_host_connection(stream, host_identity, "selfcheck").await {
                    eprintln!("selfcheck host side: {err:#}");
                }
            }
            Err(err) => eprintln!("selfcheck accept failed: {err}"),
        }
    });

    let stream = TcpStream::connect(addr).await?;
    let mut conn =
        tokio::time::timeout(Duration::from_secs(10), client_handshake(stream, &identity))
            .await
            .context("handshake timeout")??;
    println!("handshake ok · sas {}", conn.peer.sas);
    conn.writer
        .write_control(&protocol::control(pb::control::Msg::AuthReq(
            pb::AuthRequest {
                password: "selfcheck".into(),
                request_2fa: false,
                totp: String::new(),
                client_name: "selfcheck".into(),
                permission: "control".into(),
            },
        )))
        .await?;
    let auth = tokio::time::timeout(Duration::from_secs(10), conn.reader.read_control())
        .await
        .context("auth timeout")??;
    match auth.msg {
        Some(pb::control::Msg::AuthResp(resp)) if resp.ok => println!("auth ok"),
        other => bail!("auth failed: {other:?}"),
    }
    for _ in 0..3 {
        let t = now_ms();
        conn.writer.write_control(&protocol::ping(t)).await?;
        let reply = tokio::time::timeout(Duration::from_secs(5), conn.reader.read_control())
            .await
            .context("pong timeout")??;
        match reply.msg {
            Some(pb::control::Msg::Pong(pong)) => {
                println!("ping {} ms", now_ms().saturating_sub(pong.t_ms));
            }
            other => bail!("expected pong, got {other:?}"),
        }
    }
    let _ = conn
        .writer
        .write_control(&protocol::bye("selfcheck done"))
        .await;
    let _ = tokio::time::timeout(Duration::from_secs(2), host_task).await;
    println!("selfcheck passed");
    Ok(())
}

fn message_name(msg: &pb::control::Msg) -> &'static str {
    match msg {
        pb::control::Msg::Hello(_) => "Hello",
        pb::control::Msg::HelloAck(_) => "HelloAck",
        pb::control::Msg::AuthReq(_) => "AuthRequest",
        pb::control::Msg::AuthResp(_) => "AuthResponse",
        pb::control::Msg::Start(_) => "StartSession",
        pb::control::Msg::Accepted(_) => "SessionAccepted",
        pb::control::Msg::Rejected(_) => "SessionRejected",
        pb::control::Msg::Mouse(_) => "MouseEvent",
        pb::control::Msg::Key(_) => "KeyEvent",
        pb::control::Msg::Clipboard(_) => "ClipboardData",
        pb::control::Msg::Displays(_) => "DisplayList",
        pb::control::Msg::SelectDisplay(_) => "SelectDisplay",
        pb::control::Msg::Quality(_) => "Quality",
        pb::control::Msg::Ping(_) => "Ping",
        pb::control::Msg::Pong(_) => "Pong",
        pb::control::Msg::Bye(_) => "Bye",
        pb::control::Msg::McpCall(_) => "McpCall",
        pb::control::Msg::McpResult(_) => "McpResult",
    }
}

async fn probe_capture(display_id: i32, frames: u32, save: Option<PathBuf>) -> Result<()> {
    let displays = md_capture::list_displays().with_context(|| "list displays")?;
    if displays.is_empty() {
        bail!("no displays reported by DXGI");
    }
    for display in &displays {
        println!(
            "display {} {}x{} at ({},{}){} · {}",
            display.id,
            display.w,
            display.h,
            display.x,
            display.y,
            if display.primary { " primary" } else { "" },
            display.name
        );
    }
    let mut capturer = md_capture::ScreenCapturer::new(display_id)
        .with_context(|| format!("open display {display_id}"))?;
    let mut encoder = md_codec::H264Encoder::new(4_000_000, 30)
        .map_err(|err| anyhow::anyhow!("encoder: {err}"))?;
    let mut captured = 0u32;
    let mut encoded_count = 0u32;
    let start = std::time::Instant::now();
    while captured < frames && start.elapsed() < Duration::from_secs(10) {
        match capturer.capture() {
            Ok(Some(frame)) => {
                captured += 1;
                if captured == 1 {
                    println!(
                        "captured {}x{} stride {} ({} KB)",
                        frame.width,
                        frame.height,
                        frame.stride,
                        frame.bgra.len() / 1024
                    );
                    if let Some(path) = &save {
                        write_bmp(path, &frame.bgra, frame.width, frame.height, frame.stride)?;
                        println!("wrote {}", path.display());
                    }
                }
                match encoder.encode(
                    &frame.bgra,
                    frame.stride,
                    frame.width,
                    frame.height,
                    frame.pts_ms,
                ) {
                    Ok(Some(encoded)) => {
                        encoded_count += 1;
                        if encoded_count <= 3 || encoded.keyframe {
                            println!(
                                "encoded {}x{} key={} {} KB",
                                encoded.width,
                                encoded.height,
                                encoded.keyframe,
                                encoded.data.len() / 1024
                            );
                        }
                    }
                    Ok(None) => {}
                    Err(err) => eprintln!("encode error: {err}"),
                }
            }
            Ok(None) => tokio::time::sleep(Duration::from_millis(10)).await,
            Err(err) => bail!("capture error: {err}"),
        }
    }
    println!("done: captured {captured}, encoded {encoded_count}");
    Ok(())
}

fn write_bmp(
    path: &std::path::Path,
    bgra: &[u8],
    width: u32,
    height: u32,
    stride: usize,
) -> Result<()> {
    use std::io::Write;
    let row_size = width as usize * 4;
    let pixel_bytes = row_size * height as usize;
    let file_size = 54 + pixel_bytes;
    let mut file = std::fs::File::create(path)?;
    let mut header = Vec::with_capacity(54);
    header.extend_from_slice(b"BM");
    header.extend_from_slice(&(file_size as u32).to_le_bytes());
    header.extend_from_slice(&[0u8; 4]);
    header.extend_from_slice(&54u32.to_le_bytes());
    header.extend_from_slice(&40u32.to_le_bytes());
    header.extend_from_slice(&(width as i32).to_le_bytes());
    header.extend_from_slice(&(height as i32).to_le_bytes());
    header.extend_from_slice(&1u16.to_le_bytes());
    header.extend_from_slice(&32u16.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
    header.extend_from_slice(&2835u32.to_le_bytes());
    header.extend_from_slice(&2835u32.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    file.write_all(&header)?;
    for y in (0..height as usize).rev() {
        file.write_all(&bgra[y * stride..y * stride + row_size])?;
    }
    Ok(())
}
