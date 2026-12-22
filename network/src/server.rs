use crate::{
    congestion,
    identity::Identity,
    limiter::Limiter,
    limits::{clamp_to_fd_limit, Limits},
    serve::{shutdown, Handlers},
    serve_quic::serve_conn,
    serve_tcp::serve_tcp,
    snapshot::{Key, Publication},
    Mode, ALPN,
};
use anyhow::Result;
use quinn::{crypto::rustls::QuicServerConfig, Endpoint, TransportConfig, VarInt};
use std::{future::pending, net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::watch,
    task::JoinSet,
    time::{sleep, timeout},
};
use tokio_rustls::TlsAcceptor;

/// 触发服务端优雅关机的句柄，可克隆。
#[derive(Clone)]
pub struct Shutdown(Arc<watch::Sender<bool>>);

impl Shutdown {
    /// 停止接受新连接，已有连接继续收取请求 `Limits::shutdown_linger`，让在途请求在 `Limits::shutdown_grace` 内收尾，再以关闭码 3 关闭连接。
    /// 之后 [`Server::run`] 正常返回。
    pub fn trigger(&self) {
        self.0.send_replace(true);
    }
}

pub struct Server {
    stop: Arc<watch::Sender<bool>>,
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
    congestion::apply(&mut transport);
    let crypto = QuicServerConfig::try_from(tls.clone())?;
    let mut config = quinn::ServerConfig::with_crypto(Arc::new(crypto));
    config.transport_config(Arc::new(transport));
    Ok(config)
}

impl Server {
    pub async fn bind(mut addr: SocketAddr, mode: Mode, identity: &Identity) -> Result<Self> {
        let tcp_tls = Arc::new(identity.server_config(ALPN)?);
        let quic_tls = Arc::new(identity.server_config(ALPN)?);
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
            stop: Arc::new(watch::channel(false).0),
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

    /// 开启按视野分区的生物增量同步（`MWA2`）。旧的全世界 `MWA1` 在未挂载 `with_actors` 时
    /// 返回协议不兼容。
    pub fn with_partition(mut self, service: Arc<crate::sync::PartitionService>) -> Self {
        self.handlers.partition = Some(service);
        self
    }

    /// 显式开启实时权威命令受理，并同时挂载其对应的实时只读场景同步服务。
    pub fn with_authority(mut self, service: Arc<crate::authority::AuthorityService>) -> Self {
        self.handlers.sync = Some(Arc::new(service.sync_service()));
        self.handlers.authority = Some(service);
        self
    }

    /// 优雅关机句柄。`run` 开始后调用 [`Shutdown::trigger`]。
    pub fn shutdown_handle(&self) -> Shutdown {
        Shutdown(self.stop.clone())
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
    /// 收到 [`Shutdown::trigger`] 后停止接受新连接，等在途请求收尾后正常返回。
    pub async fn run(mut self) -> Result<()> {
        let limiter = self.limiter.clone();
        let handlers = Arc::new(std::mem::take(&mut self.handlers));
        let limits = limiter.limits().clone();
        let fd_cap = clamp_to_fd_limit(limits.connections);
        let mut stop = self.stop.subscribe();
        let mut workers = JoinSet::new();
        loop {
            tokio::select! {
                _ = shutdown(&mut stop) => break,
                accepted = self.accept_tcp() => match accepted {
                    Ok((socket, peer)) => {
                        let _ = socket.set_nodelay(true);
                        let Some(permit) = limiter.connection(peer.ip(), fd_cap) else { continue };
                        workers.spawn(serve_tcp(
                            self.acceptor.clone(), socket, peer.ip(), handlers.clone(),
                            limiter.clone(), self.stop.subscribe(), permit,
                        ));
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
                    workers.spawn(serve_conn(
                        incoming, handlers.clone(), limiter.clone(), handshake, permit,
                        self.stop.subscribe(),
                    ));
                }
                Some(result) = workers.join_next(), if !workers.is_empty() => result?,
            }
        }
        // 先不再接新连接，再等已有连接收尾；超过宽限期的连接随任务一起丢弃。
        self.tcp.take();
        if let Some(endpoint) = &self.quic {
            endpoint.set_server_config(None);
        }
        let drain = async { while workers.join_next().await.is_some() {} };
        let longest = limits.shutdown_linger + limits.shutdown_grace + Duration::from_secs(1);
        let _ = timeout(longest, drain).await;
        Ok(())
    }
}
