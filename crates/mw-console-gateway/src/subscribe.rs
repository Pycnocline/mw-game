use crate::camera_push;
use crate::camera_ws;
use crate::gateway::Gateway;
use crate::server::{now_ms, ServeConfig, Services};
use crate::ws::{self, Incoming};
use serde_json::{json, Value};
use std::io::{self, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// The browser cannot set headers on a WebSocket, and the token must stay out
/// of the address, so the first frame carries `{"token": "..."}`.
pub(crate) fn subscribe(
    socket: &mut TcpStream,
    g: &Gateway,
    svc: &Services,
    key: &str,
    cfg: ServeConfig,
) -> io::Result<()> {
    let src = &*svc.view;
    ws::handshake(socket, key)?;
    let Incoming::Text(first) = ws::read_frame(socket, 125)? else {
        return Ok(());
    };
    let token = serde_json::from_str::<Value>(&first)
        .ok()
        .and_then(|v| v["token"].as_str().map(str::to_owned))
        .unwrap_or_default();
    let map_dim = serde_json::from_str::<Value>(&first)
        .ok()
        .and_then(|v| v["map"].as_str().map(str::to_owned));
    let (account, device) = match g.authenticate(&token, now_ms()) {
        Ok(who) => who,
        Err(_) => return ws::send_text(socket, r#"{"type":"error","reason":"unauthorized"}"#),
    };
    let camera = serde_json::from_str::<Value>(&first)
        .ok()
        .and_then(|v| v["camera"].as_str().map(str::to_owned));
    if let Some(id) = camera {
        return match &svc.cameras {
            Some(hub) => camera_ws::stream(socket, g, hub, (account, device), (&token, &id)),
            None => ws::send_text(socket, r#"{"type":"error","reason":"no-camera"}"#),
        };
    }
    if serde_json::from_str::<Value>(&first).is_ok_and(|v| v["alerts"] == true) {
        return match &svc.cameras {
            Some(hub) => camera_push::stream(socket, g, hub, account, &token),
            None => ws::send_text(socket, r#"{"type":"error","reason":"no-camera"}"#),
        };
    }
    socket.set_read_timeout(Some(Duration::from_millis(cfg.poll_ms)))?;
    let (mut sent, mut checked) = (None, Instant::now());
    let mut cursor = match (&svc.map, &map_dim) {
        (Some(m), Some(d)) => m.updates_since(d, u64::MAX).1,
        _ => 0,
    };
    loop {
        if let (Some(m), Some(d)) = (&svc.map, &map_dim) {
            let (ups, last) = m.updates_since(d, cursor);
            for u in ups {
                let k = u.key;
                ws::send_text(
                    socket,
                    &json!({"type":"tile","dim":u.dim,"tile":[k.level,k.tx,k.tz,u.rev]})
                        .to_string(),
                )?;
            }
            cursor = last;
        }
        let version = src.version();
        if sent != Some(version) {
            let data = src.overview(account).unwrap_or(Value::Null);
            ws::send_text(
                socket,
                &json!({"type":"view","version":version,"data":data}).to_string(),
            )?;
            sent = Some(version);
        }
        if checked.elapsed() > Duration::from_secs(30) {
            checked = Instant::now();
            if g.authenticate(&token, now_ms()).is_err() {
                return ws::send_text(socket, r#"{"type":"error","reason":"revoked"}"#);
            }
        }
        match socket.peek(&mut [0u8; 1]) {
            Ok(0) => return Ok(()),
            Ok(_) => {
                socket.set_read_timeout(Some(Duration::from_secs(2)))?;
                if matches!(ws::read_frame(socket, 125)?, Incoming::Closed) {
                    return Ok(());
                }
                socket.set_read_timeout(Some(Duration::from_millis(cfg.poll_ms)))?;
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e),
        }
        socket.flush()?;
    }
}
