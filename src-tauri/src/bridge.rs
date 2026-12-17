use crate::engine::DownloadManager;
use crate::models::{AddDownloadRequest, DownloadHeaders};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone, Default)]
pub struct PendingIncoming {
    ready: Arc<AtomicBool>,
    downloads: Arc<Mutex<Vec<IncomingBrowserDownload>>>,
    media: Arc<Mutex<Vec<IncomingBrowserMedia>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingEventsPayload {
    pub downloads: Vec<IncomingBrowserDownload>,
    pub media: Vec<IncomingBrowserMedia>,
}

impl PendingIncoming {
    pub async fn mark_ready_and_drain(&self) -> PendingEventsPayload {
        self.ready.store(true, Ordering::SeqCst);
        let downloads = std::mem::take(&mut *self.downloads.lock().await);
        let media = std::mem::take(&mut *self.media.lock().await);
        PendingEventsPayload { downloads, media }
    }

    pub async fn dispatch_download(&self, app: &AppHandle, payload: IncomingBrowserDownload) {
        if self.ready.load(Ordering::SeqCst) {
            let _ = app.emit("incoming-download", &payload);
        } else {
            self.downloads.lock().await.push(payload);
        }
    }

    pub async fn dispatch_media(&self, app: &AppHandle, payload: IncomingBrowserMedia) {
        if self.ready.load(Ordering::SeqCst) {
            let _ = app.emit("incoming-media", &payload);
        } else {
            self.media.lock().await.push(payload);
        }
    }
}

#[derive(Clone)]
struct BridgeState {
    mgr: DownloadManager,
    app: AppHandle,
    pending: PendingIncoming,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeConnectionInfo {
    pub port: u16,
    pub token: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IncomingBrowserDownload {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub referer: Option<String>,
    #[serde(default)]
    pub cookie: Option<String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub custom_headers: HashMap<String, String>,
    #[serde(default)]
    pub auto_start: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IncomingBrowserMedia {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub referer: Option<String>,
    #[serde(default)]
    pub cookie: Option<String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub custom_headers: HashMap<String, String>,
}

pub fn bridge_info_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("VeloDM")
        .join("bridge.json")
}

pub fn read_bridge_info() -> Option<BridgeConnectionInfo> {
    let text = std::fs::read_to_string(bridge_info_path()).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn write_bridge_info(port: u16, token: &str) {
    let path = bridge_info_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let info = BridgeConnectionInfo {
        port,
        token: token.to_string(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&info) {
        let _ = std::fs::write(path, json);
    }
}

pub fn bring_main_window_to_front(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

pub fn start_bridge_server(mgr: DownloadManager, app: AppHandle, pending: PendingIncoming) {
    tauri::async_runtime::spawn(async move {
        let settings = mgr.get_settings().await;
        let port = settings.bridge_port;

        let state = BridgeState { mgr, app, pending };
        let cors = CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any);

        let router = Router::new()
            .route("/health", get(health_handler))
            .route("/api/focus", post(focus_handler))
            .route("/api/download", post(download_handler))
            .route("/api/media", post(media_handler))
            .route("/ws", get(ws_handler))
            .layer(cors)
            .with_state(state);

        let preferred_addr = SocketAddr::from(([127, 0, 0, 1], port));
        let listener = match tokio::net::TcpListener::bind(preferred_addr).await {
            Ok(l) => {
                write_bridge_info(port, &settings.bridge_token);
                l
            }
            Err(e) => {
                crate::append_log(&format!(
                    "Bridge port {} busy ({}), binding fallback ephemeral port",
                    port, e
                ));
                match tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await {
                    Ok(l) => {
                        if let Ok(local) = l.local_addr() {
                            write_bridge_info(local.port(), &settings.bridge_token);
                        }
                        l
                    }
                    Err(e2) => {
                        crate::append_log(&format!("Bridge failed to bind: {}", e2));
                        return;
                    }
                }
            }
        };

        if let Ok(local) = listener.local_addr() {
            tracing::info!("VeloDM local bridge listening on http://{}", local);
        }
        if let Err(e) = axum::serve(listener, router).await {
            crate::append_log(&format!("Bridge server error: {}", e));
        }
    });
}

async fn verify_token(state: &BridgeState, headers: &HeaderMap) -> bool {
    let settings = state.mgr.get_settings().await;
    headers
        .get("x-velodm-token")
        .and_then(|v| v.to_str().ok())
        .map(|t| t == settings.bridge_token)
        .unwrap_or(false)
}

async fn health_handler(State(state): State<BridgeState>) -> impl IntoResponse {
    let active = state.mgr.active_count().await;
    Json(serde_json::json!({
        "status": "ok",
        "app": "VeloDM",
        "version": "0.1.0",
        "active_downloads": active
    }))
}

async fn focus_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !verify_token(&state, &headers).await {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "ok": false, "error": "Invalid or missing X-VeloDM-Token" })),
        );
    }
    bring_main_window_to_front(&state.app);
    (StatusCode::OK, Json(serde_json::json!({ "ok": true })))
}

async fn download_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Json(payload): Json<IncomingBrowserDownload>,
) -> impl IntoResponse {
    if !verify_token(&state, &headers).await {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "ok": false, "error": "Invalid or missing X-VeloDM-Token" })),
        );
    }

    let url = payload.url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Invalid or missing URL" })),
        );
    }

    if payload.auto_start {
        let req = AddDownloadRequest {
            url: url.to_string(),
            filename: payload.filename.clone(),
            save_dir: None,
            category: None,
            segments_count: None,
            speed_limit_bps: None,
            headers: Some(DownloadHeaders {
                cookie: payload.cookie.clone(),
                referer: payload.referer.clone(),
                user_agent: payload.user_agent.clone(),
                custom: payload.custom_headers.clone(),
            }),
            start_immediately: true,
        };
        match state.mgr.add_download(req).await {
            Ok(task) => {
                let _ = state.app.emit("download-added", &task);
                return (
                    StatusCode::OK,
                    Json(serde_json::json!({ "ok": true, "download_id": task.id })),
                );
            }
            Err(e) => {
                crate::append_log(&format!("Bridge auto_start download error: {}", e));
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({ "ok": false, "error": e })),
                );
            }
        }
    }

    bring_main_window_to_front(&state.app);
    state.pending.dispatch_download(&state.app, payload).await;

    (
        StatusCode::OK,
        Json(serde_json::json!({ "ok": true, "queued_for_dialog": true })),
    )
}

async fn media_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Json(payload): Json<IncomingBrowserMedia>,
) -> impl IntoResponse {
    if !verify_token(&state, &headers).await {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "ok": false, "error": "Invalid or missing X-VeloDM-Token" })),
        );
    }

    let url = payload.url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Invalid or missing media URL" })),
        );
    }

    bring_main_window_to_front(&state.app);
    state.pending.dispatch_media(&state.app, payload).await;

    (
        StatusCode::OK,
        Json(serde_json::json!({ "ok": true })),
    )
}

#[derive(Deserialize)]
struct WsQuery {
    token: Option<String>,
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(q): Query<WsQuery>,
    State(state): State<BridgeState>,
) -> impl IntoResponse {
    let settings = state.mgr.get_settings().await;
    if q.token.as_deref() != Some(settings.bridge_token.as_str()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(mut socket: WebSocket, state: BridgeState) {
    let mut rx = state.mgr.subscribe_progress();
    while let Ok(evt) = rx.recv().await {
        if let Ok(text) = serde_json::to_string(&evt) {
            if socket.send(Message::Text(text)).await.is_err() {
                break;
            }
        }
    }
}
