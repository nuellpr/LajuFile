use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::mpsc::Sender;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::engine::Command;

pub const BRIDGE_HEADER: &str = "x-lajufile-token";
pub const MAX_BODY_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BridgeAddRequest {
    pub url: String,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub referrer: Option<String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub cookie: Option<String>,
    /// yt-dlp selector; when set the request is queued as a video job.
    #[serde(default)]
    pub video_format: Option<String>,
    /// Pre-estimated byte size of the selected video stream + audio.
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct FormatsRequest {
    url: String,
    #[serde(default)]
    cookie: Option<String>,
    #[serde(default)]
    referrer: Option<String>,
}

#[derive(Debug)]
pub enum BridgeAddOutcome {
    Created {
        id: i64,
        filename: String,
        size: Option<u64>,
    },
    Conflict {
        id: i64,
    },
    Invalid(String),
    ProbeFailed(String),
    Canceled,
    Internal(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeState {
    Starting,
    Bound,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeStatus {
    pub state: BridgeState,
    pub port: u16,
    pub message: Option<String>,
}

impl BridgeStatus {
    pub fn starting(port: u16) -> Self {
        Self {
            state: BridgeState::Starting,
            port,
            message: None,
        }
    }
}

pub struct BridgeServer {
    pub status: BridgeStatus,
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
}

impl BridgeServer {
    pub fn shutdown(mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
    }
}

#[derive(Clone)]
struct BridgeAppState {
    token: Arc<RwLock<String>>,
    commands: Sender<Command>,
    requests_limit: Arc<tokio::sync::Semaphore>,
    formats_limit: Arc<tokio::sync::Semaphore>,
}

pub async fn start(
    port: u16,
    token: Arc<RwLock<String>>,
    commands: Sender<Command>,
) -> BridgeServer {
    let listener = match tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
        Ok(listener) => listener,
        Err(error) => {
            return BridgeServer {
                status: BridgeStatus {
                    state: BridgeState::Error,
                    port,
                    message: Some(format!("bind 127.0.0.1:{port}: {error}")),
                },
                shutdown: None,
            };
        }
    };
    let bound_port = match listener.local_addr() {
        Ok(addr) => addr.port(),
        Err(error) => {
            return BridgeServer {
                status: BridgeStatus {
                    state: BridgeState::Error,
                    port,
                    message: Some(format!("read bridge address: {error}")),
                },
                shutdown: None,
            };
        }
    };

    let state = BridgeAppState {
        token,
        commands,
        requests_limit: Arc::new(tokio::sync::Semaphore::new(16)),
        formats_limit: Arc::new(tokio::sync::Semaphore::new(2)),
    };
    let app = router(state);
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = shutdown_rx.await;
            })
            .await;
    });

    BridgeServer {
        status: BridgeStatus {
            state: BridgeState::Bound,
            port: bound_port,
            message: None,
        },
        shutdown: Some(shutdown_tx),
    }
}

fn is_allowed_origin(origin: &HeaderValue) -> bool {
    let Ok(s) = origin.to_str() else {
        return false;
    };
    s.starts_with("chrome-extension://")
        || s.starts_with("moz-extension://")
        || s.starts_with("extension://")
        || s.starts_with("safari-web-extension://")
}

fn is_valid_port(port: &str) -> bool {
    !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok()
}

fn is_loopback_host_header(value: &HeaderValue) -> bool {
    let Ok(raw) = value.to_str() else {
        return false;
    };
    let host = raw.trim();
    if let Some(after_open) = host.strip_prefix('[') {
        let Some((addr, rest)) = after_open.split_once(']') else {
            return false;
        };
        if addr != "::1" {
            return false;
        }
        return rest.is_empty() || rest.strip_prefix(':').is_some_and(is_valid_port);
    }
    let (name, port_opt) = match host.rsplit_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (host, None),
    };
    let port_ok = port_opt.is_none_or(is_valid_port);
    port_ok && (name.eq_ignore_ascii_case("localhost") || name == "127.0.0.1")
}

async fn require_loopback_host(req: Request, next: Next) -> Response {
    let mut hosts = req.headers().get_all(header::HOST).iter();
    if !matches!((hosts.next(), hosts.next()), (Some(h), None) if is_loopback_host_header(h)) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "forbidden host" })),
        )
            .into_response();
    }
    next.run(req).await
}

fn router(state: BridgeAppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/rules", get(rules))
        .route("/downloads", post(downloads))
        .route("/video", post(video))
        .route("/video/formats", post(video_formats))
        .route("/wake", post(wake))
        .route("/shutdown", post(shutdown))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(
            CorsLayer::new()
                .allow_origin(AllowOrigin::predicate(|origin, _| {
                    is_allowed_origin(origin)
                }))
                .allow_methods([Method::GET, Method::POST])
                .allow_headers([header::CONTENT_TYPE, HeaderName::from_static(BRIDGE_HEADER)]),
        )
        .layer(middleware::from_fn(require_loopback_host))
        .with_state(state)
}

async fn health() -> Json<Value> {
    Json(json!({ "version": env!("CARGO_PKG_VERSION") }))
}

async fn wake(
    State(state): State<BridgeAppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    authorize(&headers, &state.token)?;
    if state.commands.send(Command::WakeWindow).is_err() {
        return Err(internal("engine stopped"));
    }
    Ok(Json(json!({ "ok": true })))
}

async fn shutdown(
    State(state): State<BridgeAppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if headers.contains_key(header::ORIGIN) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "forbidden origin" })),
        ));
    }
    authorize(&headers, &state.token)?;
    if state.commands.send(Command::RequestExit).is_err() {
        return Err(internal("engine stopped"));
    }
    Ok(Json(json!({ "ok": true })))
}

fn authorize_and_pair(
    headers: &HeaderMap,
    state: &BridgeAppState,
) -> Result<(), (StatusCode, Json<Value>)> {
    authorize(headers, &state.token)?;
    let _ = state.commands.send(Command::MarkBrowserPaired);
    Ok(())
}

async fn rules(
    State(state): State<BridgeAppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    authorize_and_pair(&headers, &state)?;
    let (reply, response) = tokio::sync::oneshot::channel();
    if state.commands.send(Command::GetRules { reply }).is_err() {
        return Err(internal("engine stopped"));
    }
    let (excluded_domains, captured_extensions) =
        tokio::time::timeout(Duration::from_secs(5), response)
            .await
            .map_err(|_| internal("engine timeout"))?
            .map_err(|_| internal("engine stopped"))?;
    Ok(Json(json!({
        "excluded_domains": excluded_domains,
        "captured_extensions": captured_extensions,
    })))
}

async fn downloads(
    State(state): State<BridgeAppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    authorize_and_pair(&headers, &state)?;
    let _permit = state.requests_limit.try_acquire().map_err(|_| {
        (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "bridge busy" })),
        )
    })?;
    let mut request: BridgeAddRequest =
        serde_json::from_slice(&body).map_err(|_| invalid_body())?;
    request.video_format = request
        .video_format
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if let Some(selector) = request.video_format.as_deref()
        && !lajufile_core::video::is_valid_video_selector(selector)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid video_format" })),
        ));
    }
    queue_add(&state, request).await
}

async fn video(
    State(state): State<BridgeAppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    authorize_and_pair(&headers, &state)?;
    let _permit = state.requests_limit.try_acquire().map_err(|_| {
        (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "bridge busy" })),
        )
    })?;
    let mut request: BridgeAddRequest =
        serde_json::from_slice(&body).map_err(|_| invalid_body())?;
    let Some(selector) = request
        .video_format
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
    else {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "video_format is required" })),
        ));
    };
    if !lajufile_core::video::is_valid_video_selector(&selector) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid video_format" })),
        ));
    }
    request.video_format = Some(selector);
    queue_add(&state, request).await
}

async fn video_formats(
    State(state): State<BridgeAppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    authorize_and_pair(&headers, &state)?;
    let _permit = tokio::time::timeout(
        Duration::from_secs(5),
        state.formats_limit.clone().acquire_owned(),
    )
    .await
    .map_err(|_| {
        (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "video format lookup busy, try again" })),
        )
    })?
    .map_err(|_| internal("bridge closed"))?;
    let request: FormatsRequest = serde_json::from_slice(&body).map_err(|_| invalid_body())?;

    let (reply, response) = tokio::sync::oneshot::channel();
    if state
        .commands
        .send(Command::VideoFormats {
            url: request.url,
            cookie: request.cookie,
            referrer: request.referrer,
            reply,
        })
        .is_err()
    {
        return Err(internal("engine stopped"));
    }
    let listing = tokio::time::timeout(Duration::from_secs(65), response)
        .await
        .map_err(|_| internal("engine timeout"))?
        .map_err(|_| internal("engine stopped"))?;

    match listing {
        Ok(listing) => {
            let formats: Vec<Value> = listing
                .choices
                .iter()
                .map(|choice| {
                    json!({
                        "selector": choice.selector,
                        "label": choice.label,
                        "fps": choice.fps,
                        "size": choice.size,
                    })
                })
                .collect();
            Ok(Json(json!({ "title": listing.title, "formats": formats })))
        }
        Err(message) => Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": message })),
        )),
    }
}

async fn queue_add(
    state: &BridgeAppState,
    request: BridgeAddRequest,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let (reply, response) = tokio::sync::oneshot::channel();
    if state
        .commands
        .send(Command::BridgeAdd { request, reply })
        .is_err()
    {
        return Err(internal("engine stopped"));
    }

    let outcome = tokio::time::timeout(Duration::from_secs(65), response)
        .await
        .map_err(|_| internal("engine timeout"))?
        .map_err(|_| internal("engine stopped"))?;

    Ok(match outcome {
        BridgeAddOutcome::Created { id, filename, size } => (
            StatusCode::CREATED,
            Json(json!({ "id": id, "filename": filename, "size": size })),
        ),
        BridgeAddOutcome::Conflict { id } => (
            StatusCode::CONFLICT,
            Json(json!({ "id": id, "error": "already in LajuFile" })),
        ),
        BridgeAddOutcome::Invalid(message) => {
            (StatusCode::BAD_REQUEST, Json(json!({ "error": message })))
        }
        BridgeAddOutcome::ProbeFailed(message) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": message })),
        ),
        BridgeAddOutcome::Canceled => (StatusCode::NO_CONTENT, Json(json!({}))),
        BridgeAddOutcome::Internal(message) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": message })),
        ),
    })
}

fn internal(message: &str) -> (StatusCode, Json<Value>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "error": message })),
    )
}

fn invalid_body() -> (StatusCode, Json<Value>) {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": "invalid request" })),
    )
}

fn authorize(
    headers: &HeaderMap,
    token: &Arc<RwLock<String>>,
) -> Result<(), (StatusCode, Json<Value>)> {
    let supplied = headers
        .get(BRIDGE_HEADER)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let expected = token
        .read()
        .ok()
        .map(|token| token.clone())
        .unwrap_or_default();
    if lajufile_core::settings::is_valid_token(&expected)
        && lajufile_core::checksum::constant_time_eq(supplied.as_bytes(), expected.as_bytes())
    {
        Ok(())
    } else {
        Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "unauthorized" })),
        ))
    }
}

pub(crate) fn send_loopback_http_status(
    port: u16,
    request: &str,
    timeout: Duration,
) -> Result<u16, String> {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&address, timeout)
        .map_err(|error| format!("connect failed: {error}"))?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|error| format!("read timeout: {error}"))?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|error| format!("write timeout: {error}"))?;
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("request failed: {error}"))?;

    let mut buffer = Vec::with_capacity(128);
    let mut chunk = [0u8; 256];
    while buffer.len() < 4096 {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let take = n.min(4096 - buffer.len());
                buffer.extend_from_slice(&chunk[..take]);
                if buffer.windows(2).any(|w| w == b"\r\n") {
                    break;
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(format!("response failed: {error}")),
        }
    }

    let status_line = String::from_utf8_lossy(&buffer);
    let first_line = status_line.split("\r\n").next().unwrap_or_default();
    let mut parts = first_line.split_whitespace();
    let protocol = parts.next().unwrap_or_default();
    let code = parts.next().unwrap_or_default();
    if protocol.starts_with("HTTP/")
        && let Ok(parsed) = code.parse::<u16>()
    {
        return Ok(parsed);
    }
    Err(format!("unexpected HTTP response: {first_line:?}"))
}

pub fn health_check(port: u16, timeout: Duration) -> Result<(), String> {
    let req =
        format!("GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    let code = send_loopback_http_status(port, &req, timeout)?;
    if code == 200 {
        Ok(())
    } else {
        Err(format!("unexpected health response status: {code}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    #[test]
    fn send_loopback_http_status_handles_fragmented_tcp_status_line() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut req_buf = [0u8; 256];
            let _ = stream.read(&mut req_buf);
            let _ = stream.write_all(b"HTTP/1.1 ");
            let _ = stream.flush();
            std::thread::sleep(Duration::from_millis(20));
            let _ = stream.write_all(b"200 OK\r\nContent-Length: 0\r\n\r\n");
            let _ = stream.flush();
        });

        let req =
            format!("GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        let code = send_loopback_http_status(port, &req, Duration::from_secs(2)).unwrap();
        assert_eq!(code, 200);
        server.join().unwrap();
    }
}
