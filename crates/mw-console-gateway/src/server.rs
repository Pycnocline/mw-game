use crate::assets::{self, asset, CAMERA_ATLAS};
use crate::camera::CameraHub;
use crate::command::CommandSink;
use crate::gateway::{Gateway, GatewayError};
use crate::http::{read_request, reply, reply_bytes, reply_png, reply_wasm, Request};
use crate::map::MapService;
use crate::map_http;
use crate::source::ViewSource;
use crate::subscribe::subscribe;
use mw_console_auth::AuthError;
use serde_json::{json, Value};
use std::io;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Tunables for [`serve`].
#[derive(Debug, Clone, Copy)]
pub struct ServeConfig {
    /// Open connections above this are refused with 503.
    pub max_connections: usize,
    /// How often a subscription checks for a new view version.
    pub poll_ms: u64,
}

impl Default for ServeConfig {
    fn default() -> Self {
        Self {
            max_connections: 64,
            poll_ms: 500,
        }
    }
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// What a gateway serves besides pairing.
pub struct Services {
    /// Overview views.
    pub view: Arc<dyn ViewSource>,
    /// Optional world map.
    pub map: Option<Arc<MapService>>,
    /// Optional command channel. Without it `POST /api/command` answers 404.
    pub commands: Option<Arc<dyn CommandSink>>,
    /// Optional cameras. Without them `GET /api/cameras` answers 404.
    pub cameras: Option<Arc<CameraHub>>,
}

/// Accepts connections until the listener fails. Each connection gets a
/// thread. The gateway speaks plain HTTP: bind loopback, or put a TLS proxy in
/// front (see `docs/design/web/security.md`).
pub fn serve(
    listener: TcpListener,
    gateway: Arc<Gateway>,
    source: Arc<dyn ViewSource>,
    cfg: ServeConfig,
) -> io::Result<()> {
    serve_with(
        listener,
        gateway,
        Arc::new(Services {
            view: source,
            map: None,
            commands: None,
            cameras: None,
        }),
        cfg,
    )
}

/// Like [`serve`], with the optional map. A map gets a background thread
/// that releases dirty tiles every 250 ms. Never returns unless accepting fails.
pub fn serve_with(
    listener: TcpListener,
    gateway: Arc<Gateway>,
    services: Arc<Services>,
    cfg: ServeConfig,
) -> io::Result<()> {
    serve_until(
        listener,
        gateway,
        services,
        cfg,
        Arc::new(AtomicBool::new(false)),
    )
}

/// Like [`serve_with`], but returns `Ok(())` soon after `stop` becomes true,
/// closing the listener. Open WebSocket sessions end when their browser closes.
/// Hosts that start and stop a gateway with each game use this.
pub fn serve_until(
    listener: TcpListener,
    gateway: Arc<Gateway>,
    services: Arc<Services>,
    cfg: ServeConfig,
    stop: Arc<AtomicBool>,
) -> io::Result<()> {
    if let Some(m) = &services.map {
        let (m, stop) = (m.clone(), stop.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(250));
                m.refresh(now_ms());
            }
        });
    }
    listener.set_nonblocking(true)?;
    let open = Arc::new(AtomicUsize::new(0));
    while !stop.load(Ordering::Relaxed) {
        let mut socket = match listener.accept() {
            Ok((socket, _)) => socket,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(25));
                continue;
            }
            Err(e) => return Err(e),
        };
        socket.set_nonblocking(false)?;
        if open.fetch_add(1, Ordering::SeqCst) >= cfg.max_connections {
            open.fetch_sub(1, Ordering::SeqCst);
            let _ = reply(&mut socket, "503 Service Unavailable", "text/plain", "忙");
            continue;
        }
        let (g, s, o) = (gateway.clone(), services.clone(), open.clone());
        std::thread::spawn(move || {
            let _ = socket.set_write_timeout(Some(Duration::from_secs(3)));
            let _ = socket.set_read_timeout(Some(Duration::from_secs(3)));
            if handle(&mut socket, (&g, &s), cfg).is_err() {
                let _ = reply(&mut socket, "400 Bad Request", "text/plain", "请求无效");
            }
            o.fetch_sub(1, Ordering::SeqCst);
        });
    }
    Ok(())
}

fn fail(socket: &mut TcpStream, e: GatewayError) -> io::Result<()> {
    let (status, text) = match e {
        GatewayError::Auth(AuthError::Unknown | AuthError::CodeUsed | AuthError::CodeExpired) => {
            ("401 Unauthorized", "配对码或令牌无效")
        }
        GatewayError::Auth(AuthError::TooManyDevices) => ("409 Conflict", "设备数已达上限"),
        GatewayError::Auth(_) => ("401 Unauthorized", "令牌已失效，请重新配对"),
        GatewayError::RateLimited(_) => ("429 Too Many Requests", "请求过于频繁"),
        GatewayError::Storage | GatewayError::Random => {
            ("500 Internal Server Error", "服务暂不可用")
        }
    };
    reply(socket, status, "text/plain", text)
}

fn handle(
    socket: &mut TcpStream,
    (g, svc): (&Gateway, &Services),
    cfg: ServeConfig,
) -> io::Result<()> {
    let src = &*svc.view;
    let req = read_request(socket)?;
    if req.method == "GET" {
        if let Some((mime, body)) = asset(&req.path) {
            return reply(socket, "200 OK", mime, body);
        }
        if req.path == "/camera-atlas.png" {
            return reply_png(socket, CAMERA_ATLAS);
        }
    }
    if req.method == "GET" && req.path.starts_with("/api/map/") {
        let Some(map) = &svc.map else {
            return reply(socket, "404 Not Found", "text/plain", "没有地图");
        };
        return match map_http::authed(g, &req, now_ms()) {
            Ok(account) => map_http::route(socket, &req, account, map).map(|_| ()),
            Err(e) => fail(socket, e),
        };
    }
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/mode") => reply(
            socket,
            "200 OK",
            "application/json",
            r#"{"mode":"gateway"}"#,
        ),
        ("POST", "/api/pair") => {
            let v: Value =
                serde_json::from_slice(&req.body).map_err(|_| io::ErrorKind::InvalidInput)?;
            let code = v["code"].as_str().unwrap_or("");
            let name: String = v["name"]
                .as_str()
                .unwrap_or("浏览器")
                .chars()
                .take(24)
                .collect();
            match g.pair(code, &name, now_ms()) {
                Ok(p) => reply(
                    socket,
                    "200 OK",
                    "application/json",
                    &json!({"token": p.token, "device": p.device, "account": p.account})
                        .to_string(),
                ),
                Err(e) => fail(socket, e),
            }
        }
        ("GET", "/api/overview") => match auth(g, &req) {
            Ok((account, _)) => match src.overview(account) {
                Some(v) => reply(socket, "200 OK", "application/json", &v.to_string()),
                None => reply(socket, "404 Not Found", "text/plain", "没有可见的内容"),
            },
            Err(e) => fail(socket, e),
        },
        ("GET", "/api/cameras") => match (&svc.cameras, auth(g, &req)) {
            (None, _) => reply(socket, "404 Not Found", "text/plain", "没有监控"),
            (Some(hub), Ok((account, _))) => reply(
                socket,
                "200 OK",
                "application/json",
                &hub.listing(account).to_string(),
            ),
            (_, Err(e)) => fail(socket, e),
        },
        ("GET", "/api/snapshot") => match auth(g, &req) {
            Ok((account, _)) if !g.commands.snapshot_allowed(account, now_ms()) => reply(
                socket,
                "429 Too Many Requests",
                "text/plain",
                "too_frequent",
            ),
            Ok((account, _)) => match src.snapshot(account) {
                Ok(bytes) => reply_bytes(socket, "\"snapshot\"", &bytes),
                Err(reason) => reply(socket, "409 Conflict", "text/plain", &reason),
            },
            Err(e) => fail(socket, e),
        },
        ("GET", "/rehearsal.wasm") => match assets::rehearsal_wasm() {
            Some(bytes) => reply_wasm(socket, &bytes),
            None => reply(socket, "404 Not Found", "text/plain", "没有预演模块"),
        },
        ("POST", "/api/command") => command(socket, g, svc, &req, None),
        ("POST", "/api/command/confirm") => {
            let parsed: Option<(u64, String)> = serde_json::from_slice::<Value>(&req.body)
                .ok()
                .and_then(|v| Some((v["ticket"].as_u64()?, v.get("envelope")?.to_string())));
            match parsed {
                Some(p) => command(socket, g, svc, &req, Some(p)),
                None => reply(
                    socket,
                    "400 Bad Request",
                    "text/plain",
                    "需要 ticket 与 envelope",
                ),
            }
        }
        ("POST", "/api/logout") => match auth(g, &req).and_then(|(a, d)| g.revoke(a, d)) {
            Ok(()) => reply(socket, "200 OK", "text/plain", "已退出"),
            Err(e) => fail(socket, e),
        },
        ("GET", "/ws") => match &req.ws_key {
            Some(key) => subscribe(socket, g, svc, key, cfg),
            None => Err(io::ErrorKind::InvalidInput.into()),
        },
        _ => reply(socket, "404 Not Found", "text/plain", "未知路径"),
    }
}

/// `POST /api/command` and `/api/command/confirm`. For the confirm form the
/// envelope and its ticket come out of the wrapper body.
fn command(
    socket: &mut TcpStream,
    g: &Gateway,
    svc: &Services,
    req: &Request,
    confirm: Option<(u64, String)>,
) -> io::Result<()> {
    let Some(sink) = &svc.commands else {
        return reply(socket, "404 Not Found", "text/plain", "指令未启用");
    };
    let who = match auth(g, req) {
        Ok(who) => who,
        Err(e) => return fail(socket, e),
    };
    let (body, ticket) = match &confirm {
        Some((t, envelope)) => (envelope.as_bytes(), Some(*t)),
        None => (req.body.as_slice(), None),
    };
    let (status, out) =
        g.commands
            .submit(&**sink, who, svc.view.version(), (body, ticket), now_ms());
    reply(socket, status, "application/json", &out)
}

fn auth(g: &Gateway, req: &Request) -> Result<(u64, u32), GatewayError> {
    let t = req.bearer.as_deref().unwrap_or("");
    g.authenticate(t, now_ms())
}
