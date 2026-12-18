use anyhow::Result;
use mw_network::{
    fetch_chunk,
    identity::Identity,
    probe,
    snapshot::{Publication, Snapshot, Transfer, MAX_BYTES},
    trust::Trust,
    Mode, Server, Transport,
};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

const POS: [i32; 3] = [125, -1, 17];

#[tokio::test]
async fn reconnect_switches_transport_and_resumes_or_refreshes() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let trust = Trust::Pinned(id.fingerprint());
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id).await?;
    let addr = server.local_addr();
    let base = Snapshot::new(POS, 17, vec![0; MAX_BYTES])?;
    let mut bytes = base.bytes().to_vec();
    bytes[110] = 1;
    bytes[MAX_BYTES - 1] = 2;
    let current = Snapshot::new(POS, 18, bytes)?;
    let mut value = Publication::new(base.clone());
    value.advance(current.clone())?;
    let count = Arc::new(AtomicUsize::new(0));
    let served = count.clone();
    let server = server.with_snapshots(move |pos| {
        served.fetch_add(1, Ordering::Relaxed);
        (pos == POS).then(|| value.clone())
    });
    tokio::spawn(server.run());

    probe(addr, Mode::Tcp, trust.clone()).await?;
    assert_eq!(count.load(Ordering::Relaxed), 0);
    for (mode, expected) in [(Mode::Quic, Transport::Quic), (Mode::Tcp, Transport::Tcp)] {
        let (path, how, value) = fetch_chunk(addr, mode, trust.clone(), POS, None).await?;
        assert_eq!((path, how), (expected, Transfer::Full));
        assert_eq!(value, current);
        let (_, how, resumed) = fetch_chunk(addr, mode, trust.clone(), POS, Some(&base)).await?;
        assert_eq!((how, &resumed), (Transfer::Delta, &current));
        let (_, how, _) = fetch_chunk(addr, mode, trust.clone(), POS, Some(&resumed)).await?;
        assert_eq!(how, Transfer::Unchanged);
    }
    // Same revision, wrong cached bytes: never patch an unconfirmed base.
    let stale = Snapshot::new(POS, 17, vec![8])?;
    let (_, how, refreshed) =
        fetch_chunk(addr, Mode::Auto, trust.clone(), POS, Some(&stale)).await?;
    assert_eq!((how, refreshed), (Transfer::Full, current));
    assert_eq!(count.load(Ordering::Relaxed), 7);

    let other = Identity::load_or_create(&home.path().join("other"))?;
    let wrong = Trust::Pinned(other.fingerprint());
    assert!(fetch_chunk(addr, Mode::Auto, wrong, POS, None)
        .await
        .is_err());
    assert_eq!(count.load(Ordering::Relaxed), 7);
    assert!(fetch_chunk(addr, Mode::Tcp, trust, [0; 3], None)
        .await
        .is_err());
    Ok(())
}

#[tokio::test]
async fn snapshots_require_opt_in_and_survive_silent_udp() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let trust = Trust::Pinned(id.fingerprint());
    let bind = || Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id);
    let server = bind().await?;
    let addr = server.local_addr();
    tokio::spawn(server.run());
    assert!(fetch_chunk(addr, Mode::Tcp, trust.clone(), POS, None)
        .await
        .is_err());
    probe(addr, Mode::Tcp, trust.clone()).await?;

    let value = Snapshot::new(POS, 1, vec![1, 2, 3])?;
    let source = Publication::new(value.clone());
    let server = bind().await?.with_snapshots(move |_| Some(source.clone()));
    let addr = server.local_addr();
    let _silent = tokio::net::UdpSocket::bind(addr).await?;
    tokio::spawn(server.run());
    let answer = fetch_chunk(addr, Mode::Auto, trust, POS, None).await?;
    assert_eq!(answer, (Transport::Tcp, Transfer::Full, value));
    Ok(())
}
