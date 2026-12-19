//! Encrypted probe, public chunks and opt-in player scene synchronization. Only the selected connection sends a request.
#![forbid(unsafe_code)]
pub mod authority;
mod client;
pub mod identity;
pub mod save_read;
mod server;
pub mod snapshot;
pub mod sync;
pub mod trust;

pub use client::{fetch_chunk, probe};
pub use server::Server;

use std::time::Duration;

pub const ALPN: &[u8] = b"mw/1";
const REQUEST: &[u8; 4] = b"PING";
const RESPONSE: &[u8; 4] = b"PONG";
const DEADLINE: Duration = Duration::from_secs(8);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Auto,
    Quic,
    Tcp,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Transport {
    Quic,
    Tcp,
}

fn check_quic_protocol(conn: &quinn::Connection) -> anyhow::Result<()> {
    let details = conn
        .handshake_data()
        .and_then(|data| data.downcast::<quinn::crypto::rustls::HandshakeData>().ok());
    anyhow::ensure!(
        details.as_ref().and_then(|data| data.protocol.as_deref()) == Some(ALPN),
        "protocol mismatch"
    );
    Ok(())
}
