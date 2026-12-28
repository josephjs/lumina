use axum::{
    extract::{
        ws::{Message as WsMessage, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::StatusCode,
    response::{Html, IntoResponse},
    routing::get,
    Router,
};
use local_ip_address::local_ip;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, RwLock};

/// Commands sent from a paired mobile phone/tablet to `LuminaApp`.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RemoteCommand {
    NextSlide,
    PreviousSlide,
    ToggleBlackout,
    ToggleClearText,
}

/// Live state broadcast from `LuminaApp` back to all connected mobile remotes.
#[derive(Debug, Clone, Serialize, Default)]
pub struct RemoteStateSnapshot {
    pub slide_title: String,
    pub slide_body: String,
    pub slide_index: usize,
    pub total_slides: usize,
    pub is_blackout: bool,
    pub is_text_cleared: bool,
}

#[derive(Clone)]
struct ServerSharedState {
    pin: String,
    cmd_tx: mpsc::UnboundedSender<RemoteCommand>,
    state_tx: broadcast::Sender<String>,
    latest_snapshot: Arc<RwLock<String>>,
}

#[derive(Deserialize)]
struct AuthQuery {
    pin: Option<String>,
}

pub struct RemoteServer {
    pub connect_url: String,
    pub pin: String,
    state_tx: broadcast::Sender<String>,
    latest_snapshot: Arc<RwLock<String>>,
}

impl RemoteServer {
    /// Spawns the embedded Axum HTTP + WebSocket remote control server on a background Tokio task.
    pub fn start(port: u16) -> (Self, mpsc::UnboundedReceiver<RemoteCommand>) {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (state_tx, _) = broadcast::channel(32);

        let pin = format!(
            "{:04}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_micros() % 10_000)
                .unwrap_or(2026)
        );

        let ip = local_ip()
            .map(|addr| addr.to_string())
            .unwrap_or_else(|_| "127.0.0.1".into());
        let connect_url = format!("http://{}:{}/?pin={}", ip, port, pin);

        let initial_json = serde_json::to_string(&RemoteStateSnapshot::default())
            .unwrap_or_else(|_| "{}".into());
        let latest_snapshot = Arc::new(RwLock::new(initial_json));

        let shared = ServerSharedState {
            pin: pin.clone(),
            cmd_tx,
            state_tx: state_tx.clone(),
            latest_snapshot: Arc::clone(&latest_snapshot),
        };

        tokio::spawn(async move {
            let app = Router::new()
                .route("/", get(serve_mobile_ui))
                .route("/ws", get(ws_handler))
                .with_state(shared);

            let addr = SocketAddr::from(([0, 0, 0, 0], port));
            match tokio::net::TcpListener::bind(addr).await {
                Ok(listener) => {
                    tracing::info!("Lumina Remote Server listening on {}", addr);
                    if let Err(e) = axum::serve(listener, app).await {
                        tracing::error!("Remote server error: {}", e);
                    }
                }
                Err(e) => {
                    tracing::error!("Failed to bind remote server on {}: {}", addr, e);
                }
            }
        });

        let server = Self {
            connect_url,
            pin,
            state_tx,
            latest_snapshot,
        };

        (server, cmd_rx)
    }

    /// Pushes updated slide info and blackout/clear status to all connected mobile clickers.
    pub fn broadcast_state(&self, snapshot: &RemoteStateSnapshot) {
        if let Ok(json) = serde_json::to_string(snapshot) {
            let latest = Arc::clone(&self.latest_snapshot);
            let tx = self.state_tx.clone();
            tokio::spawn(async move {
                *latest.write().await = json.clone();
                let _ = tx.send(json);
            });
        }
    }
}

async fn serve_mobile_ui(
    Query(auth): Query<AuthQuery>,
    State(state): State<ServerSharedState>,
) -> impl IntoResponse {
    if auth.pin.as_deref() != Some(state.pin.as_str()) {
        return (
            StatusCode::UNAUTHORIZED,
            Html("<h2>Unauthorized</h2><p>Scan the QR code on the Lumina Operator Console.</p>"),
        );
    }

    (StatusCode::OK, Html(MOBILE_CLICKER_HTML))
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(auth): Query<AuthQuery>,
    State(state): State<ServerSharedState>,
) -> impl IntoResponse {
    if auth.pin.as_deref() != Some(state.pin.as_str()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }

    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: ServerSharedState) {
    let initial = state.latest_snapshot.read().await.clone();
    if socket.send(WsMessage::Text(initial.into())).await.is_err() {
        return;
    }

    let mut state_rx = state.state_tx.subscribe();

    loop {
        tokio::select! {
            Ok(json_state) = state_rx.recv() => {
                if socket.send(WsMessage::Text(json_state.into())).await.is_err() {
                    break;
                }
            }
            Some(Ok(msg)) = socket.recv() => {
                if let WsMessage::Text(text) = msg {
                    if let Ok(cmd) = serde_json::from_str::<RemoteCommand>(&text) {
                        let _ = state.cmd_tx.send(cmd);
                    }
                } else if let WsMessage::Close(_) = msg {
                    break;
                }
            }
            else => break,
        }
    }
}

/// Self-contained dark-mode mobile remote web app (works offline on local Wi-Fi).
const MOBILE_CLICKER_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no" />
<title>Lumina Stage Remote</title>
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; font-family: system-ui, -apple-system, sans-serif; }
  body { background: #111318; color: #f1f5f9; display: flex; flex-direction: column; height: 100dvh; padding: 16px; gap: 14px; }
  header { display: flex; justify-content: space-between; align-items: center; font-size: 14px; color: #94a3b8; }
  .badge { padding: 4px 10px; border-radius: 999px; font-weight: 600; font-size: 12px; background: #1e293b; }
  .badge.live { background: #14532d; color: #4ade80; }
  .card { background: #1c2029; border-radius: 14px; padding: 16px; flex: 1; display: flex; flex-direction: column; justify-content: center; overflow-y: auto; border: 1px solid #2d3342; }
  .slide-title { font-size: 15px; color: #38bdf8; font-weight: 700; margin-bottom: 8px; }
  .slide-body { font-size: 18px; line-height: 1.45; white-space: pre-line; color: #e2e8f0; }
  .toggles { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .nav { display: grid; grid-template-columns: 1fr 1.6fr; gap: 12px; height: 96px; }
  button { border: none; border-radius: 14px; font-size: 18px; font-weight: 700; color: #fff; cursor: pointer; touch-action: manipulation; }
  button:active { transform: scale(0.97); }
  .btn-secondary { background: #293040; padding: 16px; font-size: 15px; }
  .btn-secondary.active { background: #dc2626; }
  .btn-prev { background: #334155; }
  .btn-next { background: #0284c7; font-size: 22px; }
</style>
</head>
<body>
  <header>
    <span><strong>Lumina</strong> Remote</span>
    <span id="counter">Slide 1 / 1</span>
    <span id="status" class="badge">Connecting...</span>
  </header>

  <div class="card">
    <div id="title" class="slide-title">Waiting for presentation...</div>
    <div id="body" class="slide-body"></div>
  </div>

  <div class="toggles">
    <button id="btn-clear" class="btn-secondary" onclick="sendCmd('toggle_clear_text')">Clear Text</button>
    <button id="btn-black" class="btn-secondary" onclick="sendCmd('toggle_blackout')">Blackout</button>
  </div>

  <div class="nav">
    <button class="btn-prev" onclick="sendCmd('previous_slide')">← Prev</button>
    <button class="btn-next" onclick="sendCmd('next_slide')">Next →</button>
  </div>

<script>
  const params = new URLSearchParams(window.location.search);
  const pin = params.get("pin") || "";
  const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
  const wsUrl = `${proto}//${window.location.host}/ws?pin=${encodeURIComponent(pin)}`;

  let ws;
  function connect() {
    ws = new WebSocket(wsUrl);
    ws.onopen = () => {
      const el = document.getElementById("status");
      el.textContent = "Connected";
      el.classList.add("live");
    };
    ws.onmessage = (ev) => {
      const s = JSON.parse(ev.data);
      document.getElementById("title").textContent = s.slide_title || "No Slide";
      document.getElementById("body").textContent = s.slide_body || "";
      document.getElementById("counter").textContent = `Slide ${s.slide_index + 1} / ${Math.max(1, s.total_slides)}`;
      document.getElementById("btn-black").classList.toggle("active", !!s.is_blackout);
      document.getElementById("btn-clear").classList.toggle("active", !!s.is_text_cleared);
    };
    ws.onclose = () => {
      const el = document.getElementById("status");
      el.textContent = "Reconnecting...";
      el.classList.remove("live");
      setTimeout(connect, 1500);
    };
  }

  function sendCmd(action) {
    if (ws && ws.readyState === WebSocket.OPEN) {
      if (navigator.vibrate) navigator.vibrate(25);
      ws.send(JSON.stringify({ action }));
    }
  }

  connect();
</script>
</body>
</html>
"#;
