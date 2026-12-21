use anyhow::Result;
use mw_network::{
    identity::Identity,
    probe,
    trust::{private_trust, remember, Trust},
    Mode, Server, Transport,
};
use std::{net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
    time::timeout,
};

async fn serve(id: &Identity, mode: Mode) -> Result<SocketAddr> {
    let server = Server::bind("127.0.0.1:0".parse()?, mode, id).await?;
    let addr = server.local_addr();
    tokio::spawn(server.run());
    Ok(addr)
}

/// 只开 TCP 的服务端，加一个占住同号 UDP 口、从不应答的套接字。
/// 端口号由 TCP 侧分配，同号 UDP 可能正被别的测试占用，占用时换一个端口。
async fn serve_tcp_with_silent_udp(id: &Identity) -> Result<(SocketAddr, UdpSocket)> {
    for _ in 0..16 {
        let addr = serve(id, Mode::Tcp).await?;
        if let Ok(udp) = UdpSocket::bind(addr).await {
            return Ok((addr, udp));
        }
    }
    anyhow::bail!("找不到 TCP 与 UDP 同时空闲的端口")
}

#[tokio::test]
async fn both_protocols_share_one_identity_and_port() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let addr = serve(&id, Mode::Auto).await?;
    let trust = Trust::Pinned(id.fingerprint());
    assert_eq!(
        probe(addr, Mode::Quic, trust.clone()).await?,
        Transport::Quic
    );
    assert_eq!(probe(addr, Mode::Tcp, trust.clone()).await?, Transport::Tcp);
    let quic_only = serve(&id, Mode::Quic).await?;
    assert_eq!(probe(quic_only, Mode::Auto, trust).await?, Transport::Quic);
    Ok(())
}

#[tokio::test]
async fn silent_udp_falls_back_to_authenticated_tcp() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    // Hold the UDP port open without responding. No connection-refused shortcut.
    let (addr, blackhole) = serve_tcp_with_silent_udp(&id).await?;
    let reply = timeout(
        Duration::from_secs(5),
        probe(addr, Mode::Auto, Trust::Pinned(id.fingerprint())),
    )
    .await??;
    assert_eq!(reply, Transport::Tcp);
    let mut bytes = [0; 2048];
    assert!(timeout(Duration::from_secs(1), blackhole.recv(&mut bytes)).await?? > 0);
    Ok(())
}

#[tokio::test]
async fn initial_confirmation_is_explicit_and_saved_pins_cannot_be_replaced() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("server"))?;
    let store = home.path().join("player");
    let addr = serve(&id, Mode::Auto).await?;
    let untrusted = private_trust(&store, addr, None)?;
    let refusal = probe(addr, Mode::Auto, untrusted).await.unwrap_err();
    assert!(refusal.to_string().contains(&id.fingerprint()), "{refusal}");
    assert!(!store.exists());
    let confirmed = private_trust(&store, addr, Some(&id.fingerprint()))?;
    probe(addr, Mode::Tcp, confirmed.clone()).await?;
    remember(&store, addr, &confirmed)?;
    let saved = private_trust(&store, addr, None)?;
    probe(addr, Mode::Quic, saved.clone()).await?;
    remember(&store, addr, &saved)?;
    let other = Identity::load_or_create(&home.path().join("other"))?;
    assert!(private_trust(&store, addr, Some(&other.fingerprint())).is_err());
    assert!(remember(&store, addr, &Trust::Pinned(other.fingerprint())).is_err());
    let changed = serve(&other, Mode::Auto).await?;
    for mode in [Mode::Quic, Mode::Tcp, Mode::Auto] {
        let err = probe(changed, mode, saved.clone()).await.unwrap_err();
        assert!(err.to_string().contains("changed"), "{err}");
    }
    Ok(())
}

#[tokio::test]
async fn public_mode_never_trusts_a_private_self_signed_identity() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let addr = serve(&id, Mode::Auto).await?;
    for mode in [Mode::Quic, Mode::Tcp] {
        let err = probe(addr, mode, Trust::Public("mw.local".to_string()))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("certificate rejected"), "{err}");
    }
    Ok(())
}

#[tokio::test]
async fn plaintext_cannot_reach_the_application() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let addr = serve(&id, Mode::Tcp).await?;
    let mut socket = TcpStream::connect(addr).await?;
    socket.write_all(b"PING\n").await?;
    let mut data = [0; 4];
    let _ = timeout(Duration::from_secs(2), socket.read_exact(&mut data)).await?;
    assert_ne!(&data, b"PONG");
    probe(addr, Mode::Tcp, Trust::Pinned(id.fingerprint())).await?;
    Ok(())
}

#[tokio::test]
async fn fallback_does_not_waive_the_invitation() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let (addr, _blackhole) = serve_tcp_with_silent_udp(&id).await?;
    let bad = Trust::Pinned("00".repeat(32));
    let err = probe(addr, Mode::Auto, bad).await.unwrap_err();
    assert!(err.to_string().contains("changed"), "{err}");
    Ok(())
}

#[tokio::test]
async fn unavailable_transports_have_a_deadline() -> Result<()> {
    // Keep both ports bound but never answer either handshake.
    let mut pair = None;
    for _ in 0..16 {
        let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        if let Ok(udp) = UdpSocket::bind(tcp.local_addr()?).await {
            pair = Some((tcp, udp));
            break;
        }
    }
    let (tcp, _udp) = pair.ok_or_else(|| anyhow::anyhow!("找不到 TCP 与 UDP 同时空闲的端口"))?;
    let addr = tcp.local_addr()?;
    let err = timeout(
        Duration::from_secs(12),
        probe(addr, Mode::Auto, Trust::Inspect),
    )
    .await?
    .unwrap_err();
    assert!(err.to_string().contains("timed out"), "{err}");
    Ok(())
}
