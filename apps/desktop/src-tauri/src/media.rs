use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use base64::Engine;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, watch};

#[derive(Debug, Clone)]
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub display_id: i32,
}

impl Default for VideoInfo {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            codec: "h264".into(),
            display_id: 0,
        }
    }
}

pub struct MediaHub {
    tx: broadcast::Sender<Vec<u8>>,
    info_tx: watch::Sender<VideoInfo>,
    token: String,
    url: String,
}

impl Clone for MediaHub {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            info_tx: self.info_tx.clone(),
            token: self.token.clone(),
            url: self.url.clone(),
        }
    }
}

#[derive(Clone)]
struct MediaState {
    tx: broadcast::Sender<Vec<u8>>,
    info_rx: watch::Receiver<VideoInfo>,
    token: String,
}

impl MediaHub {
    pub async fn start() -> anyhow::Result<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let token = {
            use rand::RngCore;
            let mut bytes = [0u8; 18];
            rand::rngs::OsRng.fill_bytes(&mut bytes);
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
        };
        let (tx, _) = broadcast::channel(96);
        let (info_tx, info_rx) = watch::channel(VideoInfo::default());
        let state = MediaState {
            tx: tx.clone(),
            info_rx,
            token: token.clone(),
        };
        let app = Router::new()
            .route("/video", get(ws_handler))
            .route("/healthz", get(|| async { "ok" }))
            .with_state(state);
        tokio::spawn(async move {
            if let Err(err) = axum::serve(listener, app).await {
                tracing::error!(%err, "media bridge stopped");
            }
        });
        Ok(Self {
            tx,
            info_tx,
            token,
            url: format!("ws://{addr}/video"),
        })
    }

    pub fn publish(&self, packet: Vec<u8>) {
        let _ = self.tx.send(packet);
    }

    pub fn set_info(&self, info: VideoInfo) {
        let _ = self.info_tx.send(info);
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn token(&self) -> &str {
        &self.token
    }
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<MediaState>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if query.get("token").map(String::as_str) != Some(state.token.as_str()) {
        return (axum::http::StatusCode::UNAUTHORIZED, "invalid token").into_response();
    }
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

#[derive(Serialize)]
struct ConfigMessage<'a> {
    r#type: &'a str,
    width: u32,
    height: u32,
    codec: &'a str,
    display_id: i32,
}

async fn send_config(socket: &mut WebSocket, info: &VideoInfo) -> bool {
    let message = ConfigMessage {
        r#type: "video_config",
        width: info.width,
        height: info.height,
        codec: &info.codec,
        display_id: info.display_id,
    };
    let Ok(text) = serde_json::to_string(&message) else {
        return false;
    };
    socket.send(Message::Text(text.into())).await.is_ok()
}

async fn handle_socket(mut socket: WebSocket, state: MediaState) {
    let mut info_rx = state.info_rx.clone();
    let mut frames = state.tx.subscribe();
    let info = info_rx.borrow().clone();
    if !send_config(&mut socket, &info).await {
        return;
    }
    loop {
        tokio::select! {
            changed = info_rx.changed() => {
                if changed.is_err() {
                    break;
                }
                let info = info_rx.borrow().clone();
                if !send_config(&mut socket, &info).await {
                    break;
                }
            }
            packet = frames.recv() => {
                match packet {
                    Ok(packet) => {
                        if socket.send(Message::from(packet)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                }
            }
        }
    }
}

#[allow(dead_code)]
async fn _json<T: Serialize>(value: T) -> Json<T> {
    Json(value)
}

#[allow(dead_code)]
fn _assert_send_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Arc<MediaHub>>();
}
