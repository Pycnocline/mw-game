//! TCP 版的弱网代理。丢包由系统在真实链路上重传，代理看不到单个数据段，这里按效果模拟：
//! 丢一段就让这条连接上它和后面的数据晚到一个重传时间；有丢包时每条连接的速率再按
//! 丢包拥塞控制的经验式 `1.22 * 段长 / (往返 * √丢包率)` 封顶。
use super::{Dice, Line, Proxy, QUEUE};
use std::{
    io,
    net::SocketAddr,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{
        tcp::{OwnedReadHalf, OwnedWriteHalf},
        TcpListener, TcpStream,
    },
    sync::mpsc,
    task::JoinSet,
    time::Instant,
};

const SEGMENT: usize = 1460;
/// 在途（已读、未送达）的段数上限，挡住发送方，让它像真链路一样被堵住。
const WINDOW: usize = 64;

fn rate(line: Line, mbps: f64) -> f64 {
    let rtt = f64::from(line.rtt_ms) / 1000.0;
    if line.loss <= 0.0 || rtt <= 0.0 {
        return mbps;
    }
    let capped = 1.22 * SEGMENT as f64 * 8.0 / (rtt * line.loss.sqrt()) / 1e6;
    if mbps > 0.0 {
        mbps.min(capped)
    } else {
        capped
    }
}

async fn pipe(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    line: Line,
    mbps: f64,
    seed: u64,
    count: Option<Arc<AtomicU64>>,
) {
    let delay = Duration::from_millis(u64::from(line.rtt_ms)) / 2;
    let stall = Duration::from_millis(u64::from(line.rtt_ms).max(200));
    let mbps = rate(line, mbps);
    let (tx, mut rx) = mpsc::channel::<(Instant, Vec<u8>)>(WINDOW);
    let read = async move {
        let mut dice = Dice(seed | 1);
        let (mut free_at, mut last) = (Instant::now(), Instant::now());
        let mut buf = vec![0u8; SEGMENT];
        while let Ok(n @ 1..) = from.read(&mut buf).await {
            let now = Instant::now();
            let mut at = free_at.max(now);
            if mbps > 0.0 {
                at += Duration::from_secs_f64(n as f64 * 8.0 / (mbps * 1e6));
                free_at = at;
                // 排队超过路由器缓冲时不再读，让发送方等着。
                if at - now > QUEUE {
                    tokio::time::sleep_until(at - QUEUE).await;
                }
            }
            at += delay;
            if dice.hit(line.loss) {
                at += stall;
            }
            last = last.max(at);
            if tx.send((last, buf[..n].to_vec())).await.is_err() {
                break;
            }
        }
    };
    let write = async move {
        while let Some((at, data)) = rx.recv().await {
            tokio::time::sleep_until(at).await;
            if to.write_all(&data).await.is_err() {
                break;
            }
            if let Some(count) = &count {
                count.fetch_add(data.len() as u64, Ordering::Relaxed);
            }
        }
        let _ = to.shutdown().await;
    };
    tokio::join!(read, write);
}

/// 在本机随机端口起一个指向 `server` 的 TCP 代理。限速按连接算。
pub async fn tcp(server: SocketAddr, line: Line) -> io::Result<Proxy> {
    let front = TcpListener::bind("127.0.0.1:0").await?;
    let addr = front.local_addr()?;
    let down = Arc::new(AtomicU64::new(0));
    let counted = down.clone();
    let mut tasks = JoinSet::new();
    tasks.spawn(async move {
        let mut conns = JoinSet::new();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        while let Ok((client, _)) = front.accept().await {
            seed = seed.rotate_left(11).wrapping_mul(0x2545_f491_4f6c_dd1d);
            let counted = counted.clone();
            conns.spawn(async move {
                let Ok(upstream) = TcpStream::connect(server).await else {
                    return;
                };
                let _ = (client.set_nodelay(true), upstream.set_nodelay(true));
                let (client_read, client_write) = client.into_split();
                let (server_read, server_write) = upstream.into_split();
                // 三次握手本身要一个往返。
                tokio::time::sleep(Duration::from_millis(u64::from(line.rtt_ms))).await;
                tokio::join!(
                    pipe(
                        client_read,
                        server_write,
                        line,
                        line.client_up_mbps,
                        seed,
                        None
                    ),
                    pipe(
                        server_read,
                        client_write,
                        line,
                        line.server_up_mbps,
                        seed.rotate_left(29),
                        Some(counted)
                    ),
                );
            });
        }
    });
    Ok(Proxy {
        addr,
        down,
        _tasks: tasks,
    })
}
