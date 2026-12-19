//! 复现基准：逐请求建连（旧做法）与 Session 长连接，在模拟往返延迟下的耗时对比。
//!
//! 用法：`cargo run --release --locked --example session_bench -- <请求数> <往返毫秒>...`
//! 一个本地 UDP 中继给每个数据报加上单向延迟（往返的一半），不丢包不重排。
use anyhow::Result;
use mw_network::{identity::Identity, probe, trust::Trust, Mode, Server, Session};
use std::collections::HashMap;
use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{net::UdpSocket, time::sleep};

async fn delay_proxy(server: SocketAddr, one_way: Duration) -> Result<SocketAddr> {
    let front = Arc::new(UdpSocket::bind("127.0.0.1:0").await?);
    let addr = front.local_addr()?;
    tokio::spawn(async move {
        // 每个客户端端口各有一条到服务端的上行套接字，新连接不会串线。
        let mut upstream: HashMap<SocketAddr, Arc<UdpSocket>> = HashMap::new();
        let mut buf = vec![0u8; 65536];
        while let Ok((n, from)) = front.recv_from(&mut buf).await {
            let back = match upstream.get(&from) {
                Some(back) => back.clone(),
                None => {
                    let Ok(back) = UdpSocket::bind("127.0.0.1:0").await else {
                        continue;
                    };
                    if back.connect(server).await.is_err() {
                        continue;
                    }
                    let back = Arc::new(back);
                    upstream.insert(from, back.clone());
                    let (back_in, front) = (back.clone(), front.clone());
                    tokio::spawn(async move {
                        let mut buf = vec![0u8; 65536];
                        while let Ok(n) = back_in.recv(&mut buf).await {
                            let (data, front) = (buf[..n].to_vec(), front.clone());
                            tokio::spawn(async move {
                                sleep(one_way).await;
                                let _ = front.send_to(&data, from).await;
                            });
                        }
                    });
                    back
                }
            };
            let data = buf[..n].to_vec();
            tokio::spawn(async move {
                sleep(one_way).await;
                let _ = back.send(&data).await;
            });
        }
    });
    Ok(addr)
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let (count, rtts) = args
        .split_first()
        .map_or((200, vec![0, 50, 100, 150]), |(c, r)| (*c, r.to_vec()));
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id).await?;
    let real = server.local_addr();
    tokio::spawn(server.run());
    let trust = Trust::Pinned(id.fingerprint());
    // 直连（无中继、无延迟）：两种传输下，逐请求建连与长连接各 200 次。
    for (name, mode) in [("QUIC", Mode::Quic), ("TCP", Mode::Tcp)] {
        let t = Instant::now();
        for _ in 0..200 {
            probe(real, mode, trust.clone()).await?;
        }
        let fresh = t.elapsed().as_secs_f64() * 5.0;
        let session = Session::new(real, trust.clone());
        let t = Instant::now();
        for _ in 0..200 {
            session.probe(mode).await?;
        }
        println!(
            "直连 {name}：逐请求建连 {fresh:.2} ms/次，长连接 {:.2} ms/次",
            t.elapsed().as_secs_f64() * 5.0
        );
    }
    println!("requests={count}  (probe 请求，QUIC)");
    println!(
        "{:>8} {:>22} {:>22}",
        "RTT(ms)", "逐请求建连 总耗时/每次", "长连接 总耗时/每次"
    );
    for rtt in rtts {
        let addr = delay_proxy(real, Duration::from_millis(rtt / 2)).await?;
        let started = Instant::now();
        for _ in 0..count {
            probe(addr, Mode::Quic, trust.clone()).await?;
        }
        let fresh = started.elapsed();
        let session = Session::new(addr, trust.clone());
        let started = Instant::now();
        for _ in 0..count {
            session.probe(Mode::Quic).await?;
        }
        let kept = started.elapsed();
        let per = |d: Duration| d.as_secs_f64() * 1000.0 / count as f64;
        println!(
            "{rtt:>8} {:>10.0}ms / {:>6.1}ms {:>10.0}ms / {:>6.1}ms",
            fresh.as_secs_f64() * 1000.0,
            per(fresh),
            kept.as_secs_f64() * 1000.0,
            per(kept)
        );
    }
    Ok(())
}
