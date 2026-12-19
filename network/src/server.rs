use crate::{
    identity::Identity,
    snapshot::{self, Key, Publication, Source},
    Mode, ALPN, DEADLINE, REQUEST, RESPONSE,
};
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
    snapshots: Option<Source>,
    sync: Option<Arc<crate::sync::SyncService>>,
    actors: Option<Arc<crate::sync::ActorSyncService>>,
    authority: Option<Arc<crate::authority::AuthorityService>>,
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
            snapshots: None,
            sync: None,
            actors: None,
            authority: None,
            tcp,
            quic,
            addr,
            acceptor: TlsAcceptor::from(tls),
        })
    }

    /// Opt in to public, read-only data. The callback should return a cheap
    /// immutable clone, never block or access private player data. Connections
    /// authenticate the server only. No player permissions are implied.
    pub fn with_snapshots(
        mut self,
        source: impl Fn(Key) -> Option<Publication> + Send + Sync + 'static,
    ) -> Self {
        self.snapshots = Some(Arc::new(source));
        self
    }

    /// 显式开启玩家场景同步。每个请求在加密握手后独立校验票据与访问范围。
    pub fn with_sync(mut self, service: crate::sync::SyncService) -> Self {
        self.sync = Some(Arc::new(service));
        self
    }

    /// 显式开启生物种类名称表与增量位姿同步。
    pub fn with_actors(mut self, service: Arc<crate::sync::ActorSyncService>) -> Self {
        self.actors = Some(service);
        self
    }

    /// 显式开启实时权威命令受理，并同时挂载其对应的实时只读场景同步服务。
    pub fn with_authority(mut self, service: Arc<crate::authority::AuthorityService>) -> Self {
        self.sync = Some(Arc::new(service.sync_service()));
        self.authority = Some(service);
        self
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
                    let source = self.snapshots.clone();
                    let sync = self.sync.clone();
                    let actors = self.actors.clone();
                    let authority = self.authority.clone();
                    workers.spawn(async move { let _ = timeout(DEADLINE, serve_tcp(acceptor, socket, source, sync, actors, authority)).await; });
                }
                incoming = self.accept_quic(), if workers.len() < LIMIT => {
                    let incoming = incoming?;
                    let source = self.snapshots.clone();
                    let sync = self.sync.clone();
                    let actors = self.actors.clone();
                    let authority = self.authority.clone();
                    workers.spawn(async move { let _ = timeout(DEADLINE, serve_quic(incoming, source, sync, actors, authority)).await; });
                }
                Some(result) = workers.join_next(), if !workers.is_empty() => result?,
            }
        }
    }
}

async fn serve_tcp(
    acceptor: TlsAcceptor,
    socket: TcpStream,
    source: Option<Source>,
    sync: Option<Arc<crate::sync::SyncService>>,
    actors: Option<Arc<crate::sync::ActorSyncService>>,
    authority: Option<Arc<crate::authority::AuthorityService>>,
) -> Result<()> {
    let mut stream = acceptor.accept(socket).await?;
    ensure!(
        stream.get_ref().1.alpn_protocol() == Some(ALPN),
        "protocol mismatch"
    );
    let reply = reply(&mut stream, source, sync, actors, authority).await?;
    stream.write_all(&reply).await?;
    stream.shutdown().await?;
    Ok(())
}

async fn serve_quic(
    incoming: quinn::Incoming,
    source: Option<Source>,
    sync: Option<Arc<crate::sync::SyncService>>,
    actors: Option<Arc<crate::sync::ActorSyncService>>,
    authority: Option<Arc<crate::authority::AuthorityService>>,
) -> Result<()> {
    let conn = incoming.await?;
    crate::check_quic_protocol(&conn)?;
    let (mut send, mut recv) = conn.accept_bi().await?;
    let reply = reply(&mut recv, source, sync, actors, authority).await?;
    send.write_all(&reply).await?;
    send.finish()?;
    // Dropping the last connection handle early can discard buffered output.
    send.stopped().await?;
    Ok(())
}

async fn reply(
    reader: &mut (impl tokio::io::AsyncRead + Unpin),
    source: Option<Source>,
    sync: Option<Arc<crate::sync::SyncService>>,
    actors: Option<Arc<crate::sync::ActorSyncService>>,
    authority: Option<Arc<crate::authority::AuthorityService>>,
) -> Result<Vec<u8>> {
    let mut message = [0u8; REQUEST.len()];
    reader.read_exact(&mut message).await?;
    if &message == REQUEST {
        return Ok(RESPONSE.to_vec());
    }
    if &message == crate::sync::REQUEST {
        return sync
            .ok_or_else(|| anyhow::anyhow!("player sync disabled"))?
            .respond(reader)
            .await;
    }
    if &message == crate::sync::ACTOR_REQUEST {
        return actors
            .ok_or_else(|| anyhow::anyhow!("actor sync disabled"))?
            .respond(reader)
            .await;
    }
    if &message == crate::authority::CMD_REQUEST {
        return authority
            .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
            .respond(reader)
            .await;
    }
    if &message == crate::authority::ROSTER_REQUEST {
        return authority
            .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
            .respond_roster(reader)
            .await;
    }
    ensure!(&message == snapshot::REQUEST, "unknown request");
    let source = source.ok_or_else(|| anyhow::anyhow!("snapshots disabled"))?;
    let mut fields = [0; 12 + 32];
    reader.read_exact(&mut fields).await?;
    snapshot::response(&source, &fields)
}
