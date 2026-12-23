//! A WebSocket that pushes camera alerts, opened with `{"token", "alerts":
//! true}`. Each alert is a text message followed by one binary `mw-camera` key
//! frame. The remembered alerts are sent first, then new ones as they happen.

use crate::camera::{AlertKind, CameraAlert, CameraHub};
use crate::gateway::Gateway;
use crate::server::now_ms;
use crate::ws::{self, Incoming};
use serde_json::json;
use std::io::{self, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// How often a connection looks for new alerts.
const POLL: Duration = Duration::from_millis(200);

pub(crate) fn stream(
    socket: &mut TcpStream,
    g: &Gateway,
    hub: &CameraHub,
    account: u64,
    token: &str,
) -> io::Result<()> {
    let (mut sent, mut checked) = (0, Instant::now());
    socket.set_read_timeout(Some(POLL))?;
    loop {
        for alert in hub.alerts(account, sent) {
            ws::send_text(socket, &header(&alert))?;
            ws::send_binary(socket, &alert.frame)?;
            sent = alert.seq;
        }
        if checked.elapsed() > Duration::from_secs(5) {
            checked = Instant::now();
            if g.authenticate(token, now_ms()).is_err() {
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
                socket.set_read_timeout(Some(POLL))?;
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

fn header(a: &CameraAlert) -> String {
    let kind = match a.kind {
        AlertKind::Removed => "removed",
        AlertKind::PowerLost => "power-lost",
    };
    json!({"type": "camera-alert", "seq": a.seq, "kind": kind, "id": a.id,
           "name": a.name, "pos": a.pos, "game_ms": a.game_ms})
    .to_string()
}
