//! 多人并发压测：单客户端 1,000 次请求复用、>64 并发混合负载、上限拒绝、空闲与重启重连。
//!
//! 用法：`cargo run --release --locked --example multiplayer_stress -- [--clients N] [--rounds R]`
#![deny(missing_docs, unsafe_code)]

mod stats;

use anyhow::{ensure, Result};
use mw_network::{
    authority::{AuthorityCommand, AuthorityConfig, AuthorityService, LiveClient},
    identity::Identity,
    trust::Trust,
    Limits, Mode, RequestError, Server, Session,
};
use mw_session::OpId;
use stats::{create_save, make_registry, make_tickets, vm_rss_kb, Stats, POS};
use std::{
    net::SocketAddr,
    time::{Duration, Instant},
};

async fn check_single_1k(mode: Mode, id: &Identity) -> Result<()> {
    let server = Server::bind("127.0.0.1:0".parse()?, mode, id).await?;
    let (addr, limiter, stop) = (
        server.local_addr(),
        server.limiter(),
        server.shutdown_handle(),
    );
    let run = tokio::spawn(server.run());
    let session = Session::new(addr, Trust::Pinned(id.fingerprint()));
    let (mut st, start) = (Stats::default(), Instant::now());
    for _ in 0..1000 {
        let t = Instant::now();
        let res = session.probe(mode).await;
        st.record(t.elapsed(), res);
    }
    let conns = limiter.accepted_connections();
    ensure!(conns == 1, "{mode:?} expected 1 handshake, got {conns}");
    st.report(
        &format!("single_1k_{mode:?}"),
        start.elapsed(),
        conns,
        (0, 0),
    );
    stop.trigger();
    run.await??;
    Ok(())
}

async fn run_one_client(
    addr: SocketAddr,
    mode: Mode,
    trust: Trust,
    idx: usize,
    ticket: [u8; 32],
    rounds: usize,
) -> (Stats, Session, LiveClient) {
    let blocks = make_registry();
    let (probe, live) = (
        Session::new(addr, trust.clone()),
        LiveClient::new(addr, trust, ticket),
    );
    let (mut st, mut view) = (Stats::default(), None);
    for r in 0..rounds {
        let t = Instant::now();
        let res = probe.probe(mode).await;
        st.record(t.elapsed(), res);
        let t = Instant::now();
        let res = live.fetch_roster(mode).await;
        st.record(t.elapsed(), res);
        let t = Instant::now();
        let sc = live
            .fetch_scene(
                mode,
                OpId((r * 2 + 1) as u64),
                POS,
                view.as_ref(),
                &blocks,
                None,
            )
            .await;
        if let Ok((_, _, next)) = &sc {
            view = Some(next.clone());
        }
        st.record(t.elapsed(), sc.map(|_| ()));
        let cmd = AuthorityCommand::PlaceBlock {
            pos: [(idx % 16) as i32, (r % 16) as i32, 0],
            block: "base:stone".into(),
        };
        let t = Instant::now();
        let res = live
            .submit_command(mode, OpId((r * 2 + 2) as u64), &cmd)
            .await;
        st.record(t.elapsed(), res);
    }
    (st, probe, live)
}

async fn check_multiplayer(mode: Mode, id: &Identity, clients: usize, rounds: usize) -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    create_save(&save_dir)?;
    let (tickets, grants) = make_tickets(clients);
    let authority = AuthorityService::open(AuthorityConfig::new(save_dir, grants))?;
    let ticker = authority.spawn_ticker(Duration::from_millis(50));
    let limits = Limits {
        connections: 1024,
        peer_connections: 512,
        peer_requests: 512,
        requests: 512,
        unauthenticated: 256,
        player_requests: 16,
        ..Limits::default()
    };
    let server = Server::bind("127.0.0.1:0".parse()?, mode, id)
        .await?
        .with_limits(limits)?
        .with_authority(authority);
    let (addr, limiter, stop) = (
        server.local_addr(),
        server.limiter(),
        server.shutdown_handle(),
    );
    let run = tokio::spawn(server.run());
    let trust = Trust::Pinned(id.fingerprint());
    let (rss_before, start) = (vm_rss_kb(), Instant::now());
    // LiveClient::fetch_scene 借用 &dyn BlockRegistry（非 Sync），用 LocalSet 并发驱动全部客户端。
    let (mut total, rss_peak) = tokio::task::spawn_blocking(move || -> Result<(Stats, u64)> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let local = tokio::task::LocalSet::new();
        Ok(rt.block_on(local.run_until(async move {
            let handles: Vec<_> = tickets
                .into_iter()
                .enumerate()
                .map(|(i, tk)| {
                    tokio::task::spawn_local(run_one_client(
                        addr,
                        mode,
                        trust.clone(),
                        i,
                        tk,
                        rounds,
                    ))
                })
                .collect();
            let (mut total, mut held) = (Stats::default(), Vec::with_capacity(handles.len()));
            for h in handles {
                let (st, s, l) = h.await.unwrap();
                total.merge(st);
                held.push((s, l));
            }
            let peak = vm_rss_kb();
            drop(held);
            (total, peak)
        })))
    })
    .await??;
    let (wall, conns) = (start.elapsed(), limiter.accepted_connections());
    ensure!(total.other_err == 0, "{mode:?} had hard errors");
    total.report(
        &format!("multi_{mode:?}_{clients}x{rounds}"),
        wall,
        conns,
        (rss_before, rss_peak),
    );
    ticker.abort();
    stop.trigger();
    run.await??;
    Ok(())
}

async fn rebind(addr: SocketAddr, mode: Mode, id: &Identity) -> Result<Server> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        match Server::bind(addr, mode, id).await {
            Ok(s) => return Ok(s),
            Err(_) if tokio::time::Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(e) => return Err(e),
        }
    }
}

async fn check_limit(mode: Mode, id: &Identity) -> Result<()> {
    let cap = 64usize;
    let limits = Limits {
        connections: cap,
        peer_connections: 200,
        peer_requests: 200,
        ..Limits::default()
    };
    let server = Server::bind("127.0.0.1:0".parse()?, mode, id)
        .await?
        .with_limits(limits)?;
    let (addr, stop) = (server.local_addr(), server.shutdown_handle());
    let run = tokio::spawn(server.run());
    let trust = Trust::Pinned(id.fingerprint());
    let mut held = Vec::with_capacity(cap);
    for _ in 0..cap {
        let s = Session::new(addr, trust.clone());
        s.probe(mode).await?;
        held.push(s);
    }
    let extra: Vec<_> = (0..16)
        .map(|_| {
            let trust = trust.clone();
            tokio::spawn(async move {
                tokio::time::timeout(
                    Duration::from_secs(10),
                    Session::new(addr, trust).probe(mode),
                )
                .await
            })
        })
        .collect();
    let mut refused = 0usize;
    for h in extra {
        if let Ok(Err(err)) = h.await? {
            if mode == Mode::Quic {
                ensure!(
                    RequestError::of(&err) == Some(RequestError::Busy),
                    "{err:#}"
                );
            }
            refused += 1;
        }
    }
    ensure!(refused == 16, "{mode:?} expected 16 refused, got {refused}");
    held[0].probe(mode).await?;
    stop.trigger();
    run.await??;
    println!("limit_{mode:?}: cap={cap} refused={refused}/16 held_ok=true");
    Ok(())
}

async fn check_reconnect(mode: Mode, id: &Identity) -> Result<()> {
    let limits = Limits {
        app_idle: Duration::from_millis(300),
        ..Limits::default()
    };
    let server = Server::bind("127.0.0.1:0".parse()?, mode, id)
        .await?
        .with_limits(limits)?;
    let (addr, limiter, stop) = (
        server.local_addr(),
        server.limiter(),
        server.shutdown_handle(),
    );
    let run = tokio::spawn(server.run());
    let s = Session::new(addr, Trust::Pinned(id.fingerprint()));
    s.probe(mode).await?;
    tokio::time::sleep(Duration::from_millis(600)).await;
    s.probe(mode).await?;
    ensure!(limiter.accepted_connections() == 2, "{mode:?} idle");
    stop.trigger();
    run.await??;
    let server2 = rebind(addr, mode, id).await?;
    let (limiter2, stop2) = (server2.limiter(), server2.shutdown_handle());
    let run2 = tokio::spawn(server2.run());
    s.probe(mode).await?;
    ensure!(limiter2.accepted_connections() == 1, "{mode:?} restart");
    stop2.trigger();
    run2.await??;
    println!("reconnect_{mode:?}: idle_reconnect=ok restart_reconnect=ok");
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let (mut clients, mut rounds) = (96usize, 20usize);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--clients" => clients = args.next().unwrap().parse()?,
            "--rounds" => rounds = args.next().unwrap().parse()?,
            _ => anyhow::bail!("unknown arg: {arg}"),
        }
    }
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    println!(
        "multiplayer_stress os={} arch={} clients={clients} rounds={rounds} rss_start={:.1}MiB",
        std::env::consts::OS,
        std::env::consts::ARCH,
        vm_rss_kb() as f64 / 1024.0
    );
    for mode in [Mode::Quic, Mode::Tcp] {
        check_single_1k(mode, &id).await?;
        check_multiplayer(mode, &id, clients, rounds).await?;
        check_limit(mode, &id).await?;
        check_reconnect(mode, &id).await?;
    }
    Ok(())
}
