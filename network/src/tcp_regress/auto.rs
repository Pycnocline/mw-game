//! “自动”模式：先走 TCP 之后换到 QUIC，以及 UDP 被限速时大回复改走 TCP。
use super::{start, BIG};
use crate::{
    limits::Limits, netsim, session::Reply, snapshot, traffic::Counted, Mode, Session, Transport,
    REQUEST,
};
use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{
    io::{copy_bidirectional, AsyncReadExt},
    net::{TcpListener, TcpStream, UdpSocket},
    task::JoinSet,
    time::{sleep, timeout, Instant},
};

/// 把 TCP 原样转给 `server`。
async fn forward_tcp(listener: TcpListener, server: SocketAddr) {
    let mut open = JoinSet::new();
    while let Ok((mut near, _)) = listener.accept().await {
        open.spawn(async move {
            if let Ok(mut far) = TcpStream::connect(server).await {
                let _ = copy_bidirectional(&mut near, &mut far).await;
            }
        });
    }
}

/// 只有一个客户端套接字在用时的 UDP 转发；`open` 为假时全部丢弃。
async fn gated_udp(front: UdpSocket, server: SocketAddr, open: Arc<AtomicBool>) {
    let back = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    back.connect(server).await.unwrap();
    let (mut a, mut b, mut peer) = (vec![0; 65536], vec![0; 65536], None);
    loop {
        tokio::select! {
            Ok((n, from)) = front.recv_from(&mut a) => {
                if open.load(Ordering::Relaxed) {
                    peer = Some(from);
                    let _ = back.send(&a[..n]).await;
                }
            }
            Ok(n) = back.recv(&mut b) => {
                if let Some(to) = peer {
                    let _ = front.send_to(&b[..n], to).await;
                }
            }
        }
    }
}

async fn read_all((how, mut reply): (Transport, Counted<Reply>)) -> Transport {
    reply.read_to_end(&mut Vec::new()).await.unwrap();
    how
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_started_on_tcp_moves_to_quic() {
    let f = start(Limits::default(), Duration::ZERO).await;
    let front = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr = front.local_addr().unwrap();
    let listener = TcpListener::bind(addr).await.unwrap();
    let open = Arc::new(AtomicBool::new(false));
    let mut tasks = JoinSet::new();
    tasks.spawn(forward_tcp(listener, f.addr));
    tasks.spawn(gated_udp(front, f.addr, open.clone()));

    let session = Session::new(addr, f.trust.clone());
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Tcp);
    open.store(true, Ordering::Relaxed);
    let moved = timeout(Duration::from_secs(10), async {
        while session.probe(Mode::Auto).await.unwrap() != Transport::Quic {
            sleep(Duration::from_millis(50)).await;
        }
    });
    moved.await.expect("一直留在 TCP");
    // 指定 TCP 的请求不受影响。
    let (how, _) = session.request(Mode::Tcp, REQUEST).await.unwrap();
    assert_eq!(how, Transport::Tcp);
}

#[tokio::test(flavor = "multi_thread")]
async fn bulk_leaves_a_throttled_udp_path_while_small_requests_stay() {
    let f = start(Limits::default(), Duration::ZERO).await;
    // 一个大回复约 1 MiB，这个速率下要 2 秒左右。
    let line = netsim::Line {
        rtt_ms: 20,
        server_up_mbps: 4.0,
        ..Default::default()
    };
    let udp = netsim::udp(f.addr, line).await.unwrap();
    let listener = TcpListener::bind(udp.addr).await.unwrap();
    let mut tasks = JoinSet::new();
    tasks.spawn(forward_tcp(listener, f.addr));

    let session = Session::new(udp.addr, f.trust.clone());
    let query = snapshot::request(BIG, None).unwrap();
    let begin = Instant::now();
    let mut seen = Vec::new();
    while seen.iter().filter(|&&t| t == Transport::Tcp).count() < 4 {
        assert!(begin.elapsed() < Duration::from_secs(40), "{seen:?}");
        seen.push(read_all(session.request(Mode::Auto, &query).await.unwrap()).await);
    }
    assert_eq!(seen[..4], [Transport::Quic; 4], "先在 QUIC 上量够");
    assert_eq!(
        seen[seen.len() - 4..],
        [Transport::Tcp; 4],
        "换过去就不再来回跳"
    );
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Quic);
}
