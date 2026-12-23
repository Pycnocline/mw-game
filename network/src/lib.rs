//! Encrypted probe, public chunks and opt-in player scene synchronization. Only the selected connection sends a request.
#![forbid(unsafe_code)]
pub mod authority;
mod chooser;
mod client;
mod congestion;
pub mod dimension;
mod error;
mod frame;
pub mod identity;
mod limiter;
mod limits;
pub mod netsim;
pub mod save_read;
mod serve;
mod serve_quic;
mod serve_tcp;
mod server;
mod session;
mod session_tcp;
pub mod snapshot;
pub mod sync;
#[cfg(test)]
mod tcp_regress;
pub mod traffic;
pub mod trust;
pub mod web;

pub use client::{fetch_chunk, observe_fingerprint, probe};
pub use error::RequestError;
pub use limiter::Limiter;
pub use limits::Limits;
pub use server::{Server, Shutdown};
pub use session::Session;

use std::time::Duration;

/// 当前应用层协议名：长连接，回复带状态字节。QUIC 每个请求一条流，TCP 在一条 TLS
/// 连接上按 [`frame`] 的格式顺序收发。
pub const ALPN: &[u8] = b"mw/3";
/// 上一个协议版本没有按需地形和入场同步。仅用于验证旧端点会被拒绝。
pub const LEGACY_ALPN: &[u8] = b"mw/2";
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
    /// 服务端就在本进程里，没有经过网络。
    Local,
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
