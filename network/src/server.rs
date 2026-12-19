use crate::{
    identity::Identity,
    limiter::Limiter,
    limits::{clamp_to_fd_limit, Limits},
    serve::Handlers,
    serve_quic::serve_conn,
    snapshot::{Key, Publication},
    Mode, ALPN, QUIC_ALPN,
};
use anyhow::{ensure, Result};
use quinn::{crypto::rustls::QuicServerConfig, Endpoint, TransportConfig, VarInt};
use std::{future::pending, net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
    task::JoinSet,
    time::{sleep, timeout},
};
use tokio_rustls::TlsAcceptor;

pub struct Server {
    handlers: Handlers,
    limiter: Arc<Limiter>,
    tcp: Option<TcpListener>,
    quic: Option<Endpoint>,
    quic_tls: Arc<rustls::ServerConfig>,
    acceptor: TlsAcceptor,
    addr: SocketAddr,
}

/// 连接层的传输参数：请求很小，接收窗口压低；单向流不开放。
fn quic_config(tls: &Arc<rustls::ServerConfig>, limits: &Limits) -> Result<quinn::ServerConfig> {
    let mut transport = TransportConfig::default();
    transport
        .max_concurrent_bidi_streams(VarInt::from_u32(limits.streams))
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        .stream_receive_window(VarInt::from_u32(16 * 1024))
        .receive_window(VarInt::from_u32(1 << 20))
        .max_idle_timeout(Some(limits.transport_idle.try_into()?));
    let crypto = QuicServerConfig::try_from(tls.clone())?;
    let mut config = quinn::ServerConfig::with_crypto(Arc::new(crypto));
    config.transport_config(Arc::new(transport));
    Ok(config)
}

impl Server {
    pub async fn bind(mut addr: SocketAddr, mode: Mode, identity: &Identity) -> Result<Self> {
        let tcp_tls = Arc::new(identity.server_config(ALPN)?);
        let quic_tls = Arc::new(identity.server_config(QUIC_ALPN)?);
        let limits = Limits::default();
        let mut tcp = None;
        let mut quic = None;
        if mode != Mode::Quic {
            let listener = TcpListener::bind(addr).await?;
            addr = listener.local_addr()?;
            tcp = Some(listener);
        }
        if mode != Mode::Tcp {
            let endpoint = Endpoint::server(quic_config(&quic_tls, &limits)?, addr)?;
            addr = endpoint.local_addr()?;
            quic = Some(endpoint);
        }
        Ok(Self {
            handlers: Handlers::default(),
            limiter: Limiter::new(limits),
            tcp,
            quic,
            quic_tls,
            addr,
            acceptor: TlsAcceptor::from(tcp_tls),
        })
    }

    /// 覆盖默认的连接与请求上限、各类超时。
    pub fn with_limits(mut self, limits: Limits) -> Result<Self> {
        if let Some(endpoint) = &self.quic {
            endpoint.set_server_config(Some(quic_config(&self.quic_tls, &limits)?));
        }
        self.limiter = Limiter::new(limits);
        Ok(self)
    }

    /// Opt in to public, read-only data. The callback should return a cheap
    /// immutable clone, never block or access private player data. Connections
    /// authenticate the server only. No player permissions are implied.
    pub fn with_snapshots(
        mut self,
        source: impl Fn(Key) -> Option<Publication> + Send + Sync + 'static,
    ) -> Self {
        self.handlers.snapshots = Some(Arc::new(source));
        self
    }

    /// 显式开启玩家场景同步。每个请求在加密握手后独立校验票据与访问范围。
    pub fn with_sync(mut self, service: crate::sync::SyncService) -> Self {
        self.handlers.sync = Some(Arc::new(service));
        self
    }

    /// 显式开启生物种类名称表与增量位姿同步。
    pub fn with_actors(mut self, service: Arc<crate::sync::ActorSyncService>) -> Self {
        self.handlers.actors = Some(service);
        self
    }

    /// 显式开启实时权威命令受理，并同时挂载其对应的实时只读场景同步服务。
    pub fn with_authority(mut self, service: Arc<crate::authority::AuthorityService>) -> Self {
        self.handlers.sync = Some(Arc::new(service.sync_service()));
        self.handlers.authority = Some(service);
        self
    }

    /// 共享的限流器，可读取连接计数。
    pub fn limiter(&self) -> Arc<Limiter> {
        self.limiter.clone()
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    async fn accept_tcp(&self) -> std::io::Result<(TcpStream, SocketAddr)> {
        match &self.tcp {
            Some(socket) => socket.accept().await,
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
    /// their own connection. Over-limit peers are refused before any
    /// expensive handshake work, and transient `accept` errors never stop the loop.
    pub async fn run(mut self) -> Result<()> {
        let limiter = self.limiter.clone();
        let limits = limiter.limits().clone();
        let handlers = Arc::new(std::mem::take(&mut self.handlers));
        let fd_cap = clamp_to_fd_limit(limits.connections);
        let mut workers = JoinSet::new();
        loop {
            tokio::select! {
                accepted = self.accept_tcp() => match accepted {
                    Ok((socket, peer)) => {
                        let Some(permit) = limiter.connection(peer.ip(), fd_cap) else { continue };
                        let (acceptor, handlers) = (self.acceptor.clone(), handlers.clone());
                        let total = limits.handshake + limits.handle;
                        workers.spawn(async move {
                            let _permit = permit;
                            let _ = timeout(total, serve_tcp(acceptor, socket, handlers)).await;
                        });
                    }
                    Err(_) => sleep(Duration::from_millis(50)).await,
                },
                incoming = self.accept_quic() => {
                    let incoming = incoming?;
                    let ip = incoming.remote_address().ip();
                    let Some(handshake) = limiter.handshake() else {
                        incoming.refuse();
                        continue;
                    };
                    let Some(permit) = limiter.connection(ip, usize::MAX) else {
                        incoming.refuse();
                        continue;
                    };
                    workers.spawn(serve_conn(incoming, handlers.clone(), limiter.clone(), handshake, permit));
                }
                Some(result) = workers.join_next(), if !workers.is_empty() => result?,
            }
        }
    }
}

/// 兼容 `mw/1`：一条 TCP 连接一个请求。TCP 的长连接在后续分期实现。
async fn serve_tcp(
    acceptor: TlsAcceptor,
    socket: TcpStream,
    handlers: Arc<Handlers>,
) -> Result<()> {
    let mut stream = acceptor.accept(socket).await?;
    ensure!(
        stream.get_ref().1.alpn_protocol() == Some(ALPN),
        "protocol mismatch"
    );
    let reply = handlers.reply(&mut stream).await?;
    stream.write_all(&reply).await?;
    stream.shutdown().await?;
    Ok(())
}
