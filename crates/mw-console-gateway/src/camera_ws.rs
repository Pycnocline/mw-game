//! A WebSocket watching one camera: binary `mw-camera` frames, server to
//! browser only.

use crate::camera::CameraHub;
use crate::gateway::Gateway;
use crate::server::now_ms;
use crate::ws::{self, Incoming};
use std::io::{self, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How often a viewer connection looks for a new frame.
const POLL: Duration = Duration::from_millis(100);

/// Streams `id` to an authenticated device until it closes or is revoked.
/// The handshake and the first (token) message have already happened.
pub(crate) fn stream(
    socket: &mut TcpStream,
    g: &Gateway,
    hub: &Arc<CameraHub>,
    (account, device): (u64, u32),
    (token, id): (&str, &str),
) -> io::Result<()> {
    if !hub.allowed(account, id) {
        return ws::send_text(socket, r#"{"type":"error","reason":"no-camera"}"#);
    }
    g.audit_camera(account, device, id, now_ms());
    let mut viewer = hub.join(id);
    let mut checked = Instant::now();
    socket.set_read_timeout(Some(POLL))?;
    loop {
        if let Some(frame) = viewer.next() {
            ws::send_binary(socket, &frame)?;
        }
        if checked.elapsed() > Duration::from_secs(5) {
            checked = Instant::now();
            if g.authenticate(token, now_ms()).is_err() {
                return ws::send_text(socket, r#"{"type":"error","reason":"revoked"}"#);
            }
            if !hub.allowed(account, id) {
                return ws::send_text(socket, r#"{"type":"error","reason":"no-camera"}"#);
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
