//! Encrypted probe, public chunks and opt-in player scene synchronization. Only the selected connection sends a request.
#![forbid(unsafe_code)]
pub mod authority;
mod client;
mod error;
pub mod identity;
mod limiter;
mod limits;
pub mod save_read;
mod serve;
mod serve_quic;
mod server;
mod session;
pub mod snapshot;
pub mod sync;
pub mod trust;

pub use client::{fetch_chunk, probe};
pub use error::RequestError;
pub use limiter::Limiter;
pub use limits::Limits;
pub use server::Server;
pub use session::Session;

use std::time::Duration;

/// TCP 的应用层协议名：一条连接一个请求。
pub const ALPN: &[u8] = b"mw/1";
/// QUIC 的应用层协议名：长连接，每请求一条流，回复带状态字节。
pub const QUIC_ALPN: &[u8] = b"mw/2";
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
        details.as_ref().and_then(|data| data.protocol.as_deref()) == Some(QUIC_ALPN),
        "protocol mismatch"
    );
    Ok(())
}
