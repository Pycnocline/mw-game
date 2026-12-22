use crate::{
    congestion,
    error::RequestError,
    limits::{KEEP_ALIVE, REQUEST_DEADLINE},
    session::Session,
    snapshot::{self, Key, Snapshot, Transfer},
    trust::{Trust, Verifier},
    Mode, Transport, ALPN, DEADLINE,
};
use anyhow::{ensure, Context, Result};
use quinn::{crypto::rustls::QuicClientConfig, Endpoint};
use rustls::{pki_types::ServerName, ClientConfig};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    io::AsyncReadExt,
    net::TcpStream,
    time::{sleep, timeout},
};
use tokio_rustls::{client::TlsStream, TlsConnector};

/// TLS 警报 `no_application_protocol` 的编号。
const NO_APPLICATION_PROTOCOL: u8 = 120;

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
    let mut tls = tls.clone();
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let config = QuicClientConfig::try_from(tls)?;
    let mut transport = quinn::TransportConfig::default();
    transport
        .keep_alive_interval(Some(KEEP_ALIVE))
        .max_idle_timeout(Some(Duration::from_secs(30).try_into()?));
    congestion::apply(&mut transport);
    let mut client = quinn::ClientConfig::new(Arc::new(config));
    client.transport_config(Arc::new(transport));
    let conn = endpoint
        .connect_with(client, addr, &name.to_str())?
        .await
        .map_err(|error| match error {
            // TLS 警报不携带对端版本，只能确认“没有共同协议”。
            quinn::ConnectionError::TransportError(t)
                if t.code == quinn::TransportErrorCode::crypto(NO_APPLICATION_PROTOCOL) =>
            {
                anyhow::Error::new(RequestError::Incompatible)
            }
            quinn::ConnectionError::ConnectionClosed(close)
                if close.error_code
                    == quinn::TransportErrorCode::crypto(NO_APPLICATION_PROTOCOL) =>
            {
                anyhow::Error::new(RequestError::Incompatible)
            }
            // 服务端在握手前拒绝：连接数或握手数已满。
            quinn::ConnectionError::ConnectionClosed(close)
                if close.error_code == quinn::TransportErrorCode::CONNECTION_REFUSED =>
            {
                anyhow::Error::new(RequestError::Busy)
            }
            other => other.into(),
        })?;
    crate::check_quic_protocol(&conn)?;
    Ok(Channel::Quic(conn))
}

/// TLS 警报 `no_application_protocol`：对端不说当前协议，报版本不兼容。
fn tls_error(error: std::io::Error) -> anyhow::Error {
    let no_protocol = error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<rustls::Error>())
        .is_some_and(|e| {
            matches!(
                e,
                rustls::Error::AlertReceived(rustls::AlertDescription::NoApplicationProtocol)
            )
        });
    if no_protocol {
        anyhow::Error::new(RequestError::Incompatible)
    } else {
        error.into()
    }
}

async fn tcp(addr: SocketAddr, tls: &ClientConfig, name: ServerName<'static>) -> Result<Channel> {
    let socket = TcpStream::connect(addr).await?;
    socket.set_nodelay(true)?;
    let stream = TlsConnector::from(Arc::new(tls.clone()))
        .connect(name, socket)
        .await
        .map_err(tls_error)?;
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
                // 没有共同协议时，换传输也不会改变结果，直接报版本不兼容。
                if RequestError::of(&error) == Some(RequestError::Incompatible) {
                    return Err(error);
                }
                // Keep polling the same backup if the race has already begun.
                backup.await.with_context(||format!("QUIC unavailable ({error}), TCP failed"))
            }
        },
        result = &mut backup => match result {
            Ok(conn) => Ok(conn),
            Err(error) => {
                verifier.check()?;
                if RequestError::of(&error) == Some(RequestError::Incompatible) {
                    return Err(error);
                }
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
    Session::new(addr, trust).probe(mode).await
}

pub(crate) async fn read_frame(
    reader: &mut (impl tokio::io::AsyncRead + Unpin),
) -> Result<Vec<u8>> {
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
    let session = Session::new(addr, trust);
    let (transport, mut reply) = session.request(mode, &request).await?;
    let frame = timeout(REQUEST_DEADLINE, read_frame(&mut reply))
        .await
        .context("chunk request timed out")??;
    let (kind, value) = snapshot::decode(&frame, key, local)?;
    Ok((transport, kind, value))
}

/// 只握手、不发任何应用数据，取回服务端公钥指纹。首次连接时记下它，之后按它固定。
pub async fn observe_fingerprint(addr: SocketAddr, mode: Mode) -> Result<String> {
    let (verifier, tls, name) = Verifier::config(Trust::Inspect)?;
    let attempt = timeout(DEADLINE, select(addr, mode, &tls, name, &verifier)).await;
    if let Some(pin) = verifier.seen() {
        return Ok(pin);
    }
    attempt.context("connection timed out")??;
    anyhow::bail!("server identity unavailable")
}
