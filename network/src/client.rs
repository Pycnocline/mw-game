use crate::{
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

enum Channel {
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

pub async fn probe(addr: SocketAddr, mode: Mode, trust: Trust) -> Result<Transport> {
    let (verifier, tls, name) = Verifier::config(trust)?;
    let attempt = timeout(DEADLINE, select(addr, mode, &tls, name, &verifier)).await;
    verifier.check()?;
    let mut channel = attempt.context("encrypted handshake timed out")??;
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
