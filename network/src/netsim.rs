//! 弱网模拟：本机的转发代理，给 QUIC（UDP）和 TCP 连接加往返时延、丢包和限速。只供测试与测量。
//!
//! 客户端连 [`Proxy::addr`]，代理把数据报转给真实服务端。时延两个方向各一半；限速按方向
//! 排队，队列超过 [`QUEUE`] 就丢包（相当于家用路由器的缓冲）。不模拟乱序和抖动。
use std::{
    collections::HashMap,
    io,
    net::SocketAddr,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{net::UdpSocket, sync::mpsc, task::JoinSet, time::Instant};

mod tcp;
pub use tcp::tcp;

/// 限速队列最多积压的时长，超过就丢。
pub const QUEUE: Duration = Duration::from_millis(200);

/// 一条线路。速率为 0 表示不限速。
#[derive(Clone, Copy, Debug, Default)]
pub struct Line {
    /// 往返时延，毫秒。
    pub rtt_ms: u32,
    /// 每个数据报单向丢失的概率，0 到 1。
    pub loss: f64,
    /// 服务端发往客户端的速率（开服者的上行），Mbps。
    pub server_up_mbps: f64,
    /// 客户端发往服务端的速率，Mbps。
    pub client_up_mbps: f64,
}

/// 已经起好的代理。丢弃即停止转发。
pub struct Proxy {
    /// 客户端应当连接的地址。
    pub addr: SocketAddr,
    down: Arc<AtomicU64>,
    _tasks: JoinSet<()>,
}

impl Proxy {
    /// 服务端发往客户端、实际通过代理的字节数（含协议开销，不含丢掉的）。
    pub fn server_bytes(&self) -> u64 {
        self.down.load(Ordering::Relaxed)
    }
}

struct Dice(u64);

impl Dice {
    fn hit(&mut self, p: f64) -> bool {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) as f64 / (1u64 << 53) as f64) < p
    }
}

/// 一个方向上的链路：丢包、按速率排队、再延迟送达。送达顺序与进入顺序一致。
struct Link {
    delay: Duration,
    loss: f64,
    mbps: f64,
    free_at: Instant,
    dice: Dice,
    out: mpsc::UnboundedSender<(Instant, Vec<u8>)>,
}

impl Link {
    fn push(&mut self, data: &[u8]) {
        if self.dice.hit(self.loss) {
            return;
        }
        let now = Instant::now();
        let mut start = self.free_at.max(now);
        if self.mbps > 0.0 {
            if start - now > QUEUE {
                return;
            }
            start += Duration::from_secs_f64(data.len() as f64 * 8.0 / (self.mbps * 1e6));
            self.free_at = start;
        }
        let _ = self.out.send((start + self.delay, data.to_vec()));
    }
}

fn link(
    tasks: &mut JoinSet<()>,
    line: Line,
    mbps: f64,
    seed: u64,
    socket: Arc<UdpSocket>,
    to: Option<SocketAddr>,
    count: Option<Arc<AtomicU64>>,
) -> Link {
    let (out, mut rx) = mpsc::unbounded_channel::<(Instant, Vec<u8>)>();
    tasks.spawn(async move {
        while let Some((at, data)) = rx.recv().await {
            tokio::time::sleep_until(at).await;
            let sent = match to {
                Some(to) => socket.send_to(&data, to).await,
                None => socket.send(&data).await,
            };
            if let (Ok(n), Some(count)) = (sent, &count) {
                count.fetch_add(n as u64, Ordering::Relaxed);
            }
        }
    });
    Link {
        delay: Duration::from_millis(u64::from(line.rtt_ms)) / 2,
        loss: line.loss,
        mbps,
        free_at: Instant::now(),
        dice: Dice(seed | 1),
        out,
    }
}

/// 在本机随机端口起一个指向 `server` 的代理。所有客户端共用两个方向的限速。
pub async fn udp(server: SocketAddr, line: Line) -> io::Result<Proxy> {
    let front = Arc::new(UdpSocket::bind("127.0.0.1:0").await?);
    let addr = front.local_addr()?;
    let down = Arc::new(AtomicU64::new(0));
    let counted = down.clone();
    let mut tasks = JoinSet::new();
    tasks.spawn(async move {
        let mut inner = JoinSet::new();
        let mut peers = HashMap::<SocketAddr, mpsc::UnboundedSender<Vec<u8>>>::new();
        let (back_tx, mut back_rx) = mpsc::unbounded_channel::<(SocketAddr, Vec<u8>)>();
        // 两个方向各一个瓶颈：上行限速链路和下行限速链路。
        let mut downs = HashMap::<SocketAddr, Link>::new();
        let mut down_free = Instant::now();
        let mut buf = vec![0u8; 65536];
        loop {
            tokio::select! {
                got = front.recv_from(&mut buf) => {
                    let Ok((n, from)) = got else { continue };
                    if let std::collections::hash_map::Entry::Vacant(slot) = peers.entry(from) {
                        let Ok(upstream) = UdpSocket::bind("127.0.0.1:0").await else { continue };
                        if upstream.connect(server).await.is_err() { continue }
                        let upstream = Arc::new(upstream);
                        let seed = 0x9e37_79b9_7f4a_7c15u64 ^ u64::from(from.port());
                        downs.insert(from, link(&mut inner, line, line.server_up_mbps, seed,
                            front.clone(), Some(from), Some(counted.clone())));
                        let mut up = link(&mut inner, line, line.client_up_mbps, seed.rotate_left(17),
                            upstream.clone(), None, None);
                        let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
                        let back = back_tx.clone();
                        inner.spawn(async move {
                            let mut b = vec![0u8; 65536];
                            loop {
                                tokio::select! {
                                    Some(data) = rx.recv() => up.push(&data),
                                    Ok(n) = upstream.recv(&mut b) => {
                                        let _ = back.send((from, b[..n].to_vec()));
                                    }
                                    else => break,
                                }
                            }
                        });
                        slot.insert(tx);
                    }
                    if let Some(tx) = peers.get(&from) {
                        let _ = tx.send(buf[..n].to_vec());
                    }
                }
                Some((to, data)) = back_rx.recv() => {
                    if let Some(l) = downs.get_mut(&to) {
                        l.free_at = down_free;
                        l.push(&data);
                        down_free = l.free_at;
                    }
                }
            }
        }
    });
    Ok(Proxy {
        addr,
        down,
        _tasks: tasks,
    })
}
