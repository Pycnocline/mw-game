//! TCP 长连接的回归测试夹具；用例分在 `connection` 与 `shutdown`。
//!
//! TCP 长连接的回归测试：取消后不串回执、半帧与带载荷 PING 关连接、部分回复不重发、
//! 慢读不释放在途名额、空闲期限不被 PING 刷新、立即关机与在途关机。
use crate::{
    client::{connect, Channel},
    identity::Identity,
    limits::Limits,
    snapshot::{self, Publication, Snapshot},
    trust::Trust,
    Mode, Server, Shutdown,
};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{io::AsyncReadExt, time::Instant};

pub(super) const FAST: [i32; 3] = [1, 1, 1];
pub(super) const SLOW: [i32; 3] = [9, 9, 9];
pub(super) const BIG: [i32; 3] = [7, 7, 7];

pub(super) struct Fixture {
    pub(super) addr: SocketAddr,
    pub(super) trust: Trust,
    pub(super) limiter: Arc<crate::Limiter>,
    pub(super) stop: Shutdown,
    pub(super) run: tokio::task::JoinHandle<anyhow::Result<()>>,
    _home: tempfile::TempDir,
}

pub(super) fn publication(key: [i32; 3], size: usize) -> Publication {
    Publication::new(Snapshot::new(key, 1, vec![key[0] as u8; size]).unwrap())
}

pub(super) fn source(
    slow: Duration,
) -> impl Fn([i32; 3]) -> Option<Publication> + Send + Sync + 'static {
    move |key| {
        if key == SLOW {
            // 让出工作线程的调度权，免得阻塞住计时器，影响客户端的超时。
            tokio::task::block_in_place(|| std::thread::sleep(slow));
        }
        Some(publication(
            key,
            if key == BIG { snapshot::MAX_BYTES } else { 16 },
        ))
    }
}

pub(super) async fn start(limits: Limits, slow: Duration) -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let id = Identity::load_or_create(home.path()).unwrap();
    let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Auto, &id)
        .await
        .unwrap()
        .with_limits(limits)
        .unwrap()
        .with_snapshots(source(slow));
    let (addr, limiter, stop) = (
        server.local_addr(),
        server.limiter(),
        server.shutdown_handle(),
    );
    let run = tokio::spawn(server.run());
    Fixture {
        addr,
        trust: Trust::Pinned(id.fingerprint()),
        limiter,
        stop,
        run,
        _home: home,
    }
}

pub(super) async fn raw(
    f: &Fixture,
) -> Box<tokio_rustls::client::TlsStream<tokio::net::TcpStream>> {
    match connect(f.addr, Mode::Tcp, f.trust.clone()).await.unwrap() {
        Channel::Tcp(stream) => stream,
        Channel::Quic(_) => unreachable!(),
    }
}

/// 读到连接结束，返回收到的字节数。读不到结束（超过 `within`）则 panic。
pub(super) async fn drain(stream: &mut (impl AsyncReadExt + Unpin), within: Duration) -> usize {
    let mut total = 0;
    let mut buf = [0u8; 256];
    let end = Instant::now() + within;
    loop {
        match tokio::time::timeout_at(end, stream.read(&mut buf)).await {
            Ok(Ok(0) | Err(_)) => return total,
            Ok(Ok(n)) => total += n,
            Err(_) => panic!("connection still open after {within:?}"),
        }
    }
}

pub(super) fn limits(f: impl FnOnce(&mut Limits)) -> Limits {
    let mut l = Limits::default();
    f(&mut l);
    l
}

mod auto;
mod connection;
mod shutdown;
