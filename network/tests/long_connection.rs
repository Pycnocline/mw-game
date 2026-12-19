//! QUIC 长连接：握手次数、并发上限、空闲重连、过载与版本错误。
use anyhow::Result;
use mw_network::{identity::Identity, trust::Trust, Limits, Mode, RequestError, Server, Session};
use quinn::crypto::rustls::QuicServerConfig;
use std::{sync::Arc, time::Duration};

struct Fixture {
    session: Session,
    addr: std::net::SocketAddr,
    pin: String,
    limiter: Arc<mw_network::Limiter>,
    _home: tempfile::TempDir,
}

impl Fixture {
    fn client(&self) -> Session {
        Session::new(self.addr, Trust::Pinned(self.pin.clone()))
    }
}

async fn start(limits: Limits) -> Result<Fixture> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Quic, &id)
        .await?
        .with_limits(limits)?;
    let (addr, limiter) = (server.local_addr(), server.limiter());
    tokio::spawn(server.run());
    let pin = id.fingerprint();
    let session = Session::new(addr, Trust::Pinned(pin.clone()));
    Ok(Fixture {
        session,
        addr,
        pin,
        limiter,
        _home: home,
    })
}

#[tokio::test]
async fn one_handshake_serves_a_thousand_requests() -> Result<()> {
    let f = start(Limits::default()).await?;
    for _ in 0..1000 {
        f.session.probe(Mode::Quic).await?;
    }
    assert_eq!(f.limiter.accepted_connections(), 1);
    Ok(())
}

#[tokio::test]
async fn more_than_sixty_four_clients_all_connect() -> Result<()> {
    let f = start(Limits {
        peer_connections: 200,
        peer_requests: 200,
        ..Limits::default()
    })
    .await?;
    let clients: Vec<_> = (0..100).map(|_| Arc::new(f.client())).collect();
    let tasks: Vec<_> = clients
        .iter()
        .map(|c| {
            let c = c.clone();
            tokio::spawn(async move { c.probe(Mode::Quic).await })
        })
        .collect();
    for task in tasks {
        task.await??;
    }
    assert_eq!(f.limiter.accepted_connections(), 100);
    Ok(())
}

#[tokio::test]
async fn connection_limit_refuses_before_handshake() -> Result<()> {
    let f = start(Limits {
        connections: 1,
        ..Limits::default()
    })
    .await?;
    f.session.probe(Mode::Quic).await?;
    let error = f.client().probe(Mode::Quic).await.unwrap_err();
    assert_eq!(RequestError::of(&error), Some(RequestError::Busy));
    // 已建立的连接不受影响。
    f.session.probe(Mode::Quic).await?;
    assert_eq!(f.limiter.accepted_connections(), 1);
    Ok(())
}

#[tokio::test]
async fn idle_connection_reconnects_transparently() -> Result<()> {
    let f = start(Limits {
        app_idle: Duration::from_millis(300),
        ..Limits::default()
    })
    .await?;
    f.session.probe(Mode::Quic).await?;
    tokio::time::sleep(Duration::from_millis(700)).await;
    f.session.probe(Mode::Quic).await?;
    assert_eq!(f.limiter.accepted_connections(), 2);
    Ok(())
}

#[tokio::test]
async fn overload_is_a_typed_retryable_error_and_keeps_the_connection() -> Result<()> {
    let f = start(Limits {
        unauthenticated: 0,
        ..Limits::default()
    })
    .await?;
    for _ in 0..3 {
        let error = f.session.probe(Mode::Quic).await.unwrap_err();
        assert_eq!(RequestError::of(&error), Some(RequestError::Busy));
        assert!(RequestError::Busy.is_retryable());
    }
    assert_eq!(f.limiter.accepted_connections(), 1);
    Ok(())
}

#[tokio::test]
async fn peer_without_common_protocol_gets_a_version_error() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    // 只说旧协议名的服务端。
    let tls = Arc::new(id.server_config(mw_network::LEGACY_ALPN)?);
    let endpoint = quinn::Endpoint::server(
        quinn::ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(tls)?)),
        "127.0.0.1:0".parse()?,
    )?;
    let addr = endpoint.local_addr()?;
    tokio::spawn(async move {
        while let Some(incoming) = endpoint.accept().await {
            let _ = incoming.await;
        }
    });
    let session = Session::new(addr, Trust::Pinned(id.fingerprint()));
    for mode in [Mode::Quic, Mode::Auto] {
        let error = session.probe(mode).await.unwrap_err();
        assert_eq!(
            RequestError::of(&error),
            Some(RequestError::Incompatible),
            "{error:#}"
        );
        assert!(!RequestError::Incompatible.is_retryable());
    }
    Ok(())
}

#[tokio::test]
async fn server_restart_reconnects_transparently() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Quic, &id).await?;
    let (addr, stop) = (server.local_addr(), server.shutdown_handle());
    let run = tokio::spawn(server.run());
    let session = Session::new(addr, Trust::Pinned(id.fingerprint()));
    session.probe(Mode::Quic).await?;
    stop.trigger();
    tokio::time::timeout(Duration::from_secs(5), run).await???;
    // quinn 连接进入 draining 态期间会短暂持有 UDP 端口，轮询等待释放后同端口重启。
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let restarted = loop {
        match Server::bind(addr, Mode::Quic, &id).await {
            Ok(s) => break s,
            Err(e) if tokio::time::Instant::now() < deadline => {
                let _ = e;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(e) => return Err(e),
        }
    };
    let (limiter, stop2) = (restarted.limiter(), restarted.shutdown_handle());
    let run2 = tokio::spawn(restarted.run());
    session.probe(Mode::Quic).await?;
    assert_eq!(limiter.accepted_connections(), 1);
    stop2.trigger();
    tokio::time::timeout(Duration::from_secs(5), run2).await???;
    Ok(())
}
