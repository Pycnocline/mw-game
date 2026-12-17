use crate::{identity::Identity, Mode, ALPN, DEADLINE, REQUEST, RESPONSE};
use anyhow::{ensure, Result};
use quinn::{crypto::rustls::QuicServerConfig, Endpoint};
use std::{future::pending, net::SocketAddr, sync::Arc};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinSet,
    time::timeout,
};
use tokio_rustls::TlsAcceptor;

pub struct Server {
    tcp: Option<TcpListener>,
    quic: Option<Endpoint>,
    acceptor: TlsAcceptor,
    addr: SocketAddr,
}

impl Server {
    pub async fn bind(mut addr: SocketAddr, mode: Mode, identity: &Identity) -> Result<Self> {
        let tls = Arc::new(identity.server_config()?);
        let mut tcp = None;
        let mut quic = None;
        if mode != Mode::Quic {
            let listener = TcpListener::bind(addr).await?;
            addr = listener.local_addr()?;
            tcp = Some(listener);
        }
        if mode != Mode::Tcp {
            let config = QuicServerConfig::try_from(tls.clone())?;
            let endpoint =
                Endpoint::server(quinn::ServerConfig::with_crypto(Arc::new(config)), addr)?;
            addr = endpoint.local_addr()?;
            quic = Some(endpoint);
        }
        Ok(Self {
            tcp,
            quic,
            addr,
            acceptor: TlsAcceptor::from(tls),
        })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    async fn accept_tcp(&self) -> Result<TcpStream> {
        match &self.tcp {
            Some(socket) => Ok(socket.accept().await?.0),
            None => pending().await,
        }
    }

    async fn accept_quic(&self) -> Result<quinn::Incoming> {
        match &self.quic {
            Some(endpoint) => endpoint
                .accept()
                .await
                .ok_or_else(|| anyhow::anyhow!("UDP listener stopped")),
            None => pending().await,
        }
    }

    /// Cancellation drops all worker tasks and sockets. Bad peers only lose
    /// their own connection. Bound both active tasks and handshake lifetimes.
    pub async fn run(self) -> Result<()> {
        const LIMIT: usize = 64;
        let mut workers = JoinSet::new();
        loop {
            tokio::select! {
                stream = self.accept_tcp(), if workers.len() < LIMIT => {
                    let socket = stream?;
                    let acceptor = self.acceptor.clone();
                    workers.spawn(async move { let _ = timeout(DEADLINE, serve_tcp(acceptor, socket)).await; });
                }
                incoming = self.accept_quic(), if workers.len() < LIMIT => {
                    let incoming = incoming?;
                    workers.spawn(async move { let _ = timeout(DEADLINE, serve_quic(incoming)).await; });
                }
                Some(result) = workers.join_next(), if !workers.is_empty() => result?,
            }
        }
    }
}

async fn serve_tcp(acceptor: TlsAcceptor, socket: TcpStream) -> Result<()> {
    let mut stream = acceptor.accept(socket).await?;
    ensure!(
        stream.get_ref().1.alpn_protocol() == Some(ALPN),
        "protocol mismatch"
    );
    let mut message = [0u8; REQUEST.len()];
    stream.read_exact(&mut message).await?;
    ensure!(&message == REQUEST, "unknown request");
    stream.write_all(RESPONSE).await?;
    stream.shutdown().await?;
    Ok(())
}

async fn serve_quic(incoming: quinn::Incoming) -> Result<()> {
    let conn = incoming.await?;
    crate::check_quic_protocol(&conn)?;
    let (mut send, mut recv) = conn.accept_bi().await?;
    let mut message = [0u8; REQUEST.len()];
    recv.read_exact(&mut message).await?;
    ensure!(&message == REQUEST, "unknown request");
    send.write_all(RESPONSE).await?;
    send.finish()?;
    // Dropping the last connection handle early can discard buffered output.
    send.stopped().await?;
    Ok(())
}
