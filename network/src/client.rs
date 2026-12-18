use crate::{
    snapshot::{self, Key, Snapshot, Transfer},
    trust::{Trust, Verifier},
    Mode, Transport, ALPN, DEADLINE, REQUEST, RESPONSE,
};
use anyhow::{ensure, Context, Result};
use quinn::{crypto::rustls::QuicClientConfig, Endpoint};
use rustls::{pki_types::ServerName, ClientConfig};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{sleep, timeout},
};
use tokio_rustls::{client::TlsStream, TlsConnector};

const HEAD_START: Duration = Duration::from_millis(250);

pub(crate) enum Channel {
    Quic(quinn::Connection),
    Tcp(Box<TlsStream<TcpStream>>),
}

async fn quic(addr: SocketAddr, tls: &ClientConfig, name: &ServerName<'_>) -> Result<Channel> {
    let bind = if addr.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let endpoint = Endpoint::client(bind.parse()?)?;
    let config = QuicClientConfig::try_from(tls.clone())?;
    let conn = endpoint
        .connect_with(
            quinn::ClientConfig::new(Arc::new(config)),
            addr,
            &name.to_str(),
        )?
        .await?;
    crate::check_quic_protocol(&conn)?;
    Ok(Channel::Quic(conn))
}

async fn tcp(addr: SocketAddr, tls: &ClientConfig, name: ServerName<'static>) -> Result<Channel> {
    let socket = TcpStream::connect(addr).await?;
    let stream = TlsConnector::from(Arc::new(tls.clone()))
        .connect(name, socket)
        .await?;
    ensure!(
        stream.get_ref().1.alpn_protocol() == Some(ALPN),
        "protocol mismatch"
    );
    Ok(Channel::Tcp(Box::new(stream)))
}

// No detached dial tasks. Returning drops the losing handshake, and a trust
// failure observed on either path aborts the whole attempt.
async fn select(
    addr: SocketAddr,
    mode: Mode,
    tls: &ClientConfig,
    name: ServerName<'static>,
    verifier: &Verifier,
) -> Result<Channel> {
    if mode == Mode::Tcp {
        return tcp(addr, tls, name).await;
    }
    let primary = quic(addr, tls, &name);
    tokio::pin!(primary);
    if mode == Mode::Quic {
        return primary.await;
    }

    let backup = async {
        sleep(HEAD_START).await;
        tcp(addr, tls, name.clone()).await
    };
    tokio::pin!(backup);
    tokio::select! {
        biased;
        result = &mut primary => match result {
            Ok(conn) => Ok(conn),
            Err(error) => {
                verifier.check()?;
                // Keep polling the same backup if the race has already begun.
                backup.await.with_context(||format!("QUIC unavailable ({error}), TCP failed"))
            }
        },
        result = &mut backup => match result {
            Ok(conn) => Ok(conn),
            Err(error) => {
                verifier.check()?;
                primary.await.with_context(||format!("TCP unavailable ({error}), QUIC failed"))
            }
        }
    }
}

pub(crate) async fn connect(addr: SocketAddr, mode: Mode, trust: Trust) -> Result<Channel> {
    let (verifier, tls, name) = Verifier::config(trust)?;
    let attempt = timeout(DEADLINE, select(addr, mode, &tls, name, &verifier)).await;
    verifier.check()?;
    attempt.context("encrypted handshake timed out")?
}

pub async fn probe(addr: SocketAddr, mode: Mode, trust: Trust) -> Result<Transport> {
    let mut channel = connect(addr, mode, trust).await?;
    timeout(DEADLINE, async {
        let mut reply = [0u8; RESPONSE.len()];
        let transport = match &mut channel {
            Channel::Quic(conn) => {
                let (mut send, mut recv) = conn.open_bi().await?;
                send.write_all(REQUEST).await?;
                send.finish()?;
                recv.read_exact(&mut reply).await?;
                Transport::Quic
            }
            Channel::Tcp(stream) => {
                stream.write_all(REQUEST).await?;
                stream.flush().await?;
                stream.read_exact(&mut reply).await?;
                Transport::Tcp
            }
        };
        ensure!(&reply == RESPONSE, "unexpected probe response");
        Ok(transport)
    })
    .await
    .context("probe timed out")?
}

async fn read_frame(reader: &mut (impl tokio::io::AsyncRead + Unpin)) -> Result<Vec<u8>> {
    let len = reader.read_u32_le().await? as usize;
    ensure!(
        (snapshot::HEADER..=snapshot::HEADER + snapshot::MAX_BYTES).contains(&len),
        "invalid snapshot length"
    );
    let mut data = vec![0; len];
    reader.read_exact(&mut data).await?;
    Ok(data)
}

/// Request one read-only record after selecting and authenticating one path.
/// Scope the cache to this server and world. Recheck the current revision
/// before publishing a result if other requests can finish concurrently.
pub async fn fetch_chunk(
    addr: SocketAddr,
    mode: Mode,
    trust: Trust,
    key: Key,
    local: Option<&Snapshot>,
) -> Result<(Transport, Transfer, Snapshot)> {
    let request = snapshot::request(key, local)?;
    let channel = connect(addr, mode, trust).await?;
    let (transport, frame) = timeout(DEADLINE, async {
        match channel {
            Channel::Quic(conn) => {
                let (mut send, mut recv) = conn.open_bi().await?;
                send.write_all(&request).await?;
                send.finish()?;
                Ok::<_, anyhow::Error>((Transport::Quic, read_frame(&mut recv).await?))
            }
            Channel::Tcp(mut stream) => {
                stream.write_all(&request).await?;
                stream.flush().await?;
                Ok((Transport::Tcp, read_frame(&mut stream).await?))
            }
        }
    })
    .await
    .context("chunk request timed out")??;
    let (kind, value) = snapshot::decode(&frame, key, local)?;
    Ok((transport, kind, value))
}
