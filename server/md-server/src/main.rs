use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use clap::Parser;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Parser)]
#[command(
    name = "md-server",
    version,
    about = "MeshDesk optional signaling server"
)]
struct Cli {
    /// TOML configuration file (bind, max_devices, log_level)
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// Bind address, overrides the config file
    #[arg(value_name = "BIND")]
    bind: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct FileConfig {
    bind: Option<String>,
    max_devices: Option<usize>,
    log_level: Option<String>,
}

const VERSION: &str = env!("CARGO_PKG_VERSION");
const DEVICE_TTL: Duration = Duration::from_secs(180);

#[derive(Clone)]
struct AppState {
    registry: Arc<Mutex<HashMap<String, Registered>>>,
    max_devices: usize,
}

#[derive(Clone)]
struct Registered {
    endpoints: Vec<String>,
    platform: String,
    pubkey: String,
    seen: Instant,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum SignalIn {
    Register {
        id: String,
        #[serde(default)]
        pubkey: String,
        #[serde(default)]
        platform: String,
        #[serde(default)]
        endpoints: Vec<String>,
        #[serde(default)]
        ttl: u64,
    },
    Lookup {
        id: String,
    },
    Ping,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum SignalOut {
    Peer {
        id: String,
        endpoints: Vec<String>,
        platform: String,
        online: bool,
    },
    Pong,
    Error {
        message: String,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let mut file_config = FileConfig::default();
    if let Some(path) = &cli.config {
        match std::fs::read_to_string(path) {
            Ok(text) => match toml::from_str::<FileConfig>(&text) {
                Ok(config) => file_config = config,
                Err(err) => {
                    eprintln!("invalid config {}: {err}", path.display());
                    std::process::exit(1);
                }
            },
            Err(err) => {
                eprintln!("could not read config {}: {err}", path.display());
                std::process::exit(1);
            }
        }
    }
    let log_filter = file_config
        .log_level
        .clone()
        .unwrap_or_else(|| "info".into());
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(log_filter)),
        )
        .init();

    let bind = cli
        .bind
        .or(file_config.bind)
        .unwrap_or_else(|| "0.0.0.0:21116".to_string());
    let state = AppState {
        registry: Arc::new(Mutex::new(HashMap::new())),
        max_devices: file_config.max_devices.unwrap_or(10_000).max(1),
    };

    let app = Router::new()
        .route("/healthz", get(healthz))
        .route("/v1/version", get(version))
        .route("/v1/signal", get(signal_ws))
        .route("/v1/devices", get(devices))
        .route("/v1/relay/alloc", post(relay_alloc))
        .with_state(state);

    let addr: SocketAddr = match bind.parse() {
        Ok(addr) => addr,
        Err(err) => {
            eprintln!("invalid bind address {bind}: {err}");
            std::process::exit(1);
        }
    };
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("could not bind {addr}: {err}");
            std::process::exit(1);
        }
    };
    tracing::info!(%addr, "md-server listening");
    if let Err(err) = axum::serve(listener, app).await {
        tracing::error!(%err, "server stopped");
    }
}

async fn healthz() -> &'static str {
    "ok"
}

async fn version() -> impl IntoResponse {
    Json(serde_json::json!({
        "version": VERSION,
        "protocol": 1,
        "features": ["signal", "registry"],
        "relay": false
    }))
}

async fn devices(State(state): State<AppState>) -> impl IntoResponse {
    sweep(&state);
    let guard = lock_registry(&state);
    let list: Vec<_> = guard
        .iter()
        .map(|(id, entry)| {
            serde_json::json!({
                "id": id,
                "platform": entry.platform,
                "pubkey": entry.pubkey,
                "endpoints": entry.endpoints,
                "lastSeenSeconds": entry.seen.elapsed().as_secs(),
            })
        })
        .collect();
    Json(serde_json::json!({ "devices": list }))
}

async fn relay_alloc() -> impl IntoResponse {
    Json(serde_json::json!({
        "available": false,
        "reason": "relay is planned for a later milestone; signaling works without it"
    }))
}

async fn signal_ws(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: AppState) {
    while let Some(Ok(message)) = socket.recv().await {
        let Message::Text(text) = message else {
            continue;
        };
        let Ok(input) = serde_json::from_str::<SignalIn>(&text) else {
            let _ = send(
                &mut socket,
                &SignalOut::Error {
                    message: "invalid signal message".into(),
                },
            )
            .await;
            continue;
        };
        match input {
            SignalIn::Register {
                id,
                pubkey,
                platform,
                endpoints,
                ttl,
            } => {
                if id.is_empty() || endpoints.is_empty() {
                    let _ = send(
                        &mut socket,
                        &SignalOut::Error {
                            message: "id and endpoints are required".into(),
                        },
                    )
                    .await;
                    continue;
                }
                let ttl = Duration::from_secs(ttl.clamp(30, 600));
                {
                    let mut guard = lock_registry(&state);
                    if !guard.contains_key(&id) && guard.len() >= state.max_devices {
                        if let Some(oldest) = guard
                            .iter()
                            .min_by_key(|(_, entry)| entry.seen)
                            .map(|(key, _)| key.clone())
                        {
                            guard.remove(&oldest);
                        }
                    }
                    guard.insert(
                        id.clone(),
                        Registered {
                            endpoints: endpoints.clone(),
                            platform: platform.clone(),
                            pubkey,
                            seen: Instant::now(),
                        },
                    );
                }
                tracing::info!(%id, ?ttl, "device registered");
                let _ = send(
                    &mut socket,
                    &SignalOut::Peer {
                        id,
                        endpoints,
                        platform,
                        online: true,
                    },
                )
                .await;
            }
            SignalIn::Lookup { id } => {
                sweep(&state);
                let reply = {
                    let guard = lock_registry(&state);
                    match guard.get(&id) {
                        Some(entry) => SignalOut::Peer {
                            id,
                            endpoints: entry.endpoints.clone(),
                            platform: entry.platform.clone(),
                            online: true,
                        },
                        None => SignalOut::Peer {
                            id,
                            endpoints: vec![],
                            platform: String::new(),
                            online: false,
                        },
                    }
                };
                let _ = send(&mut socket, &reply).await;
            }
            SignalIn::Ping => {
                let _ = send(&mut socket, &SignalOut::Pong).await;
            }
        }
    }
}

async fn send(socket: &mut WebSocket, message: &SignalOut) -> Result<(), axum::Error> {
    let text = serde_json::to_string(message).unwrap_or_else(|_| "{}".into());
    socket.send(Message::Text(text.into())).await
}

fn lock_registry(state: &AppState) -> std::sync::MutexGuard<'_, HashMap<String, Registered>> {
    state
        .registry
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn sweep(state: &AppState) {
    let mut guard = lock_registry(state);
    guard.retain(|_, entry| entry.seen.elapsed() < DEVICE_TTL);
}
