use crate::gamepad::{ClientMsg, ControllerSnapshot, MotionConfig, ServerMsg, VirtualGamepad};
use crate::tls::ensure_tls_config;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use std::net::{SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

const INDEX_HTML: &str = include_str!("../static/index.html");
const APP_JS: &str = include_str!("../static/app.js");
const MANIFEST_JSON: &str = include_str!("../static/manifest.json");
const SW_JS: &str = include_str!("../static/sw.js");

#[derive(Clone)]
pub struct AppState {
    pub gamepad: Arc<Mutex<VirtualGamepad>>,
    pub config: Arc<Mutex<MotionConfig>>,
    pub broadcast_tx: broadcast::Sender<ServerMsg>,
    pub connected_clients: Arc<AtomicUsize>,
    pub last_event: Arc<Mutex<String>>,
    pub ca_cert_pem: Arc<String>,
}

pub fn get_lan_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .map(|addr| addr.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string())
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/sw.js", get(serve_sw))
        .route("/static/app.js", get(serve_app_js))
        .route("/static/manifest.json", get(serve_manifest))
        .route("/ca.crt", get(serve_ca_cert))
        .route("/ws", get(ws_handler))
        .with_state(state)
}

async fn serve_index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn serve_sw() -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/javascript; charset=utf-8"),
            (
                header::HeaderName::from_static("service-worker-allowed"),
                "/",
            ),
        ],
        SW_JS,
    )
        .into_response()
}

async fn serve_app_js() -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        APP_JS,
    )
        .into_response()
}

async fn serve_manifest() -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/manifest+json; charset=utf-8")],
        MANIFEST_JSON,
    )
        .into_response()
}

async fn serve_ca_cert(State(state): State<AppState>) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/x-x509-ca-cert"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"webpad-ca.crt\"",
            ),
        ],
        state.ca_cert_pem.as_str().to_string(),
    )
        .into_response()
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: AppState) {
    state.connected_clients.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut last) = state.last_event.lock() {
        *last = "Phone connected".to_string();
    }

    // Send current config immediately on connect (drop MutexGuard before .await)
    let initial_cfg = state.config.lock().ok().map(|cfg| cfg.clone());
    if let Some(cfg) = initial_cfg {
        if let Ok(json) = serde_json::to_string(&ServerMsg::Config { config: cfg }) {
            let _ = socket.send(Message::Text(json.into())).await;
        }
    }

    let mut rx = state.broadcast_tx.subscribe();

    loop {
        tokio::select! {
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(parsed) = serde_json::from_str::<ClientMsg>(&text) {
                            let preset_changed =
                                matches!(&parsed, ClientMsg::SetPreset { .. });
                            if let Ok(mut gp) = state.gamepad.lock() {
                                gp.handle(parsed);
                            }
                            if preset_changed {
                                let save_result = match state.config.lock() {
                                    Ok(config) => crate::config::save_motion_config(&config),
                                    Err(_) => Err("Tuning config lock poisoned".to_string()),
                                };
                                if let Err(error) = save_result {
                                    if let Ok(mut last) = state.last_event.lock() {
                                        *last =
                                            format!("Could not save tuning config: {error}");
                                    }
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
            outgoing = rx.recv() => {
                if let Ok(msg) = outgoing {
                    if let Ok(json) = serde_json::to_string(&msg) {
                        if socket.send(Message::Text(json.into())).await.is_err() {
                            break;
                        }
                    }
                }
            }
        }
    }

    let remaining = state.connected_clients.fetch_sub(1, Ordering::Relaxed) - 1;
    if remaining == 0 {
        if let Ok(mut gp) = state.gamepad.lock() {
            gp.reset_all();
        }
    }
    if let Ok(mut last) = state.last_event.lock() {
        *last = "Phone disconnected".to_string();
    }
}

pub struct ServerHandle {
    pub url: String,
    pub ca_cert_path: PathBuf,
    pub connected_clients: Arc<AtomicUsize>,
    pub last_event: Arc<Mutex<String>>,
    pub gamepad: Arc<Mutex<VirtualGamepad>>,
    pub config: Arc<Mutex<MotionConfig>>,
    pub broadcast_tx: broadcast::Sender<ServerMsg>,
    shutdown_handle: axum_server::Handle,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl ServerHandle {
    pub fn start(
        port: u16,
        dry_run: bool,
        config: Arc<Mutex<MotionConfig>>,
        rt: &tokio::runtime::Handle,
    ) -> Result<Self, String> {
        let lan_ip = get_lan_ip();
        let (broadcast_tx, _) = broadcast::channel(32);

        let gamepad = VirtualGamepad::new(dry_run, Arc::clone(&config), broadcast_tx.clone())?;
        let gamepad = Arc::new(Mutex::new(gamepad));

        let tls = rt.block_on(ensure_tls_config(&lan_ip))?;
        let connected_clients = Arc::new(AtomicUsize::new(0));
        let last_event = Arc::new(Mutex::new(
            "Waiting for phone connection...".to_string(),
        ));

        let state = AppState {
            gamepad: Arc::clone(&gamepad),
            config: Arc::clone(&config),
            broadcast_tx: broadcast_tx.clone(),
            connected_clients: Arc::clone(&connected_clients),
            last_event: Arc::clone(&last_event),
            ca_cert_pem: Arc::new(tls.ca_cert_pem),
        };

        let app = build_router(state);
        let addr: SocketAddr = format!("0.0.0.0:{port}")
            .parse()
            .map_err(|e| format!("Invalid bind address: {e}"))?;
        let shutdown_handle = axum_server::Handle::new();
        let handle_clone = shutdown_handle.clone();

        let task = rt.spawn(async move {
            let _ = axum_server::bind_rustls(addr, tls.config)
                .handle(handle_clone)
                .serve(app.into_make_service())
                .await;
        });

        Ok(Self {
            url: format!("https://{lan_ip}:{port}"),
            ca_cert_path: tls.ca_cert_path,
            connected_clients,
            last_event,
            gamepad,
            config,
            broadcast_tx,
            shutdown_handle,
            task: Some(task),
        })
    }

    pub fn snapshot(&self) -> ControllerSnapshot {
        self.gamepad
            .lock()
            .map(|gp| gp.snapshot())
            .unwrap_or_default()
    }

    pub fn push_config(&self) {
        if let Ok(cfg) = self.config.lock() {
            let _ = self.broadcast_tx.send(ServerMsg::Config {
                config: cfg.clone(),
            });
        }
    }

    pub fn stop(&mut self) {
        self.shutdown_handle.shutdown();
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}
