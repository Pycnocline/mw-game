//! TCP 长连接：握手次数、两条通道、空闲重连、过载、版本错误与优雅关机。
use anyhow::Result;
use mw_network::{
    identity::Identity,
    sync::{sync_actors_with, ActorClient, ActorPublication, ActorSyncService},
    trust::Trust,
    Limiter, Limits, Mode, RequestError, Server, Session, Shutdown,
};
use mw_runtime::NameTable;
use std::{sync::Arc, time::Duration};
use tokio::{net::TcpListener, task::JoinHandle};
use tokio_rustls::TlsAcceptor;

struct Fixture {
    addr: std::net::SocketAddr,
    pin: String,
    limiter: Arc<Limiter>,
    stop: Shutdown,
    run: JoinHandle<Result<()>>,
    _home: tempfile::TempDir,
}

impl Fixture {
    fn client(&self) -> Session {
        Session::new(self.addr, Trust::Pinned(self.pin.clone()))
    }
}

async fn start(mode: Mode, limits: Limits) -> Result<Fixture> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let names = NameTable::from_names(vec!["base:wanderer".into()]).unwrap();
    let actors = Arc::new(ActorSyncService::world_wide(
        ActorPublication::new(&names)?,
        |ticket| (*ticket == [7; 32]).then_some((mw_session::PlayerId(7), 1)),
    ));
    let server = Server::bind("127.0.0.1:0".parse()?, mode, &id)
        .await?
        .with_limits(limits)?
        .with_actors(actors);
    let (addr, limiter, stop) = (
        server.local_addr(),
        server.limiter(),
        server.shutdown_handle(),
    );
    let run = tokio::spawn(server.run());
    Ok(Fixture {
        addr,
        pin: id.fingerprint(),
        limiter,
        stop,
        run,
        _home: home,
    })
}

#[tokio::test]
async fn one_handshake_serves_a_thousand_tcp_requests() -> Result<()> {
    let f = start(Mode::Tcp, Limits::default()).await?;
    let session = f.client();
    for _ in 0..1000 {
        session.probe(Mode::Tcp).await?;
    }
    assert_eq!(f.limiter.accepted_connections(), 1);
    Ok(())
}

#[tokio::test]
async fn small_requests_and_bulk_replies_use_separate_connections() -> Result<()> {
    let f = start(Mode::Tcp, Limits::default()).await?;
    let session = f.client();
    let names = NameTable::from_names(vec!["base:wanderer".into()]).unwrap();
    let mut actors = ActorClient::new(&names);
    for _ in 0..20 {
        session.probe(Mode::Tcp).await?;
        sync_actors_with(&session, Mode::Tcp, [7; 32], &mut actors).await?;
    }
    assert_eq!(
        f.limiter.accepted_connections(),
        2,
        "命令通道与大回复通道各一条"
    );
    Ok(())
}

#[tokio::test]
async fn idle_tcp_connection_reconnects_transparently() -> Result<()> {
    let f = start(
        Mode::Tcp,
        Limits {
            app_idle: Duration::from_millis(300),
            ..Limits::default()
        },
    )
    .await?;
    let session = f.client();
    session.probe(Mode::Tcp).await?;
    tokio::time::sleep(Duration::from_millis(700)).await;
    session.probe(Mode::Tcp).await?;
    assert_eq!(f.limiter.accepted_connections(), 2);
    Ok(())
}

#[tokio::test]
async fn tcp_overload_is_typed_and_keeps_the_connection() -> Result<()> {
    let f = start(
        Mode::Tcp,
        Limits {
            unauthenticated: 0,
            ..Limits::default()
        },
    )
    .await?;
    let session = f.client();
    for _ in 0..3 {
        let error = session.probe(Mode::Tcp).await.unwrap_err();
        assert_eq!(RequestError::of(&error), Some(RequestError::Busy));
    }
    assert_eq!(f.limiter.accepted_connections(), 1);
    Ok(())
}

#[tokio::test]
async fn tcp_connection_limit_refuses_extra_clients_only() -> Result<()> {
    let f = start(
        Mode::Tcp,
        Limits {
            connections: 1,
            ..Limits::default()
        },
    )
    .await?;
    let first = f.client();
    first.probe(Mode::Tcp).await?;
    assert!(f.client().probe(Mode::Tcp).await.is_err());
    first.probe(Mode::Tcp).await?;
    Ok(())
}

#[tokio::test]
async fn legacy_tcp_server_is_reported_as_incompatible() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let acceptor = TlsAcceptor::from(Arc::new(id.server_config(mw_network::LEGACY_ALPN)?));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            let _ = acceptor.accept(socket).await;
        }
    });
    let session = Session::new(addr, Trust::Pinned(id.fingerprint()));
    for mode in [Mode::Tcp, Mode::Auto] {
        let error = session.probe(mode).await.unwrap_err();
        assert_eq!(
            RequestError::of(&error),
            Some(RequestError::Incompatible),
            "{mode:?}: {error:#}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn graceful_shutdown_closes_both_transports_and_run_returns() -> Result<()> {
    let f = start(Mode::Auto, Limits::default()).await?;
    let (quic, tcp) = (f.client(), f.client());
    quic.probe(Mode::Quic).await?;
    tcp.probe(Mode::Tcp).await?;
    f.stop.trigger();
    let result = tokio::time::timeout(Duration::from_secs(8), f.run).await??;
    assert!(result.is_ok());
    // 服务端已经关闭：新请求明确失败，不会挂起。
    for (session, mode) in [(&quic, Mode::Quic), (&tcp, Mode::Tcp)] {
        let outcome = tokio::time::timeout(Duration::from_secs(20), session.probe(mode)).await?;
        assert!(outcome.is_err(), "{mode:?}");
    }
    Ok(())
}

#[tokio::test]
async fn more_than_sixty_four_tcp_clients_all_connect() -> Result<()> {
    let f = start(
        Mode::Tcp,
        Limits {
            peer_connections: 200,
            peer_requests: 200,
            ..Limits::default()
        },
    )
    .await?;
    let clients: Vec<_> = (0..100).map(|_| Arc::new(f.client())).collect();
    let tasks: Vec<_> = clients
        .iter()
        .map(|c| {
            let c = c.clone();
            tokio::spawn(async move { c.probe(Mode::Tcp).await })
        })
        .collect();
    for task in tasks {
        task.await??;
    }
    assert_eq!(f.limiter.accepted_connections(), 100);
    f.stop.trigger();
    tokio::time::timeout(Duration::from_secs(8), f.run).await???;
    Ok(())
}

#[tokio::test]
async fn tcp_server_restart_reconnects_transparently() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id).await?;
    let (addr, stop) = (server.local_addr(), server.shutdown_handle());
    let run = tokio::spawn(server.run());
    let session = Session::new(addr, Trust::Pinned(id.fingerprint()));
    session.probe(Mode::Tcp).await?;
    stop.trigger();
    tokio::time::timeout(Duration::from_secs(5), run).await???;
    let restarted = Server::bind(addr, Mode::Tcp, &id).await?;
    let (limiter, stop2) = (restarted.limiter(), restarted.shutdown_handle());
    let run2 = tokio::spawn(restarted.run());
    session.probe(Mode::Tcp).await?;
    assert_eq!(limiter.accepted_connections(), 1);
    stop2.trigger();
    tokio::time::timeout(Duration::from_secs(5), run2).await???;
    Ok(())
}
