//! 分进程加密回环。主进程只跑服务端，子进程的玩家各持一条独立的长连接。
//! 在 network 目录执行 `cargo run --release --locked --example receipt_loopback -- tcp 8 20 small 16`。
//! 参数依次为 quic/tcp、并发玩家数、每人轮数、small/large/split、可选的每玩家预算（MiB）。
//! split 沿用 large 的规模，每位玩家读取独立的 21 个区块，施加全服缓存压力。
//! 每轮先完整读取 21 个区块，再重发 11 个年龄的请求。第六参数 near 改为只重试 0、1、3、7。
//! 只记重同步信号，不插入额外请求。锁计数排除预热，服务端内存和在途峰值包含预热。
mod server;

use anyhow::{bail, ensure, Context, Result};
use mw_network::{sync::Client, trust::Trust, Mode, RequestError};
use mw_session::OpId;
use mw_world::{BlockDef, ChunkPos, Registry};
use std::{
    io::{self, Write},
    sync::{Arc, Barrier},
    time::Instant,
};

const CHUNKS: usize = 21;
// 年龄为该玩家在此操作之后已完成的场景读取次数。覆盖窗口内、边界及窗口外。
const AGES: [usize; 11] = [0, 1, 3, 7, 11, 12, 13, 14, 15, 16, 20];

#[derive(Clone, Copy)]
struct Config {
    mode: Mode,
    players: usize,
    rounds: usize,
    large: bool,
    split: bool,
    mib: usize,
    ages: &'static [usize],
}

fn registry() -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks
        .register(BlockDef::solid("base:stone", 1))
        .map_err(anyhow::Error::msg)?;
    Ok(blocks)
}

fn pos(i: usize) -> ChunkPos {
    ChunkPos::new(i as i32, 0, 0)
}

#[derive(Default)]
struct Samples {
    latency_ns: Vec<u64>,
    hits: [usize; AGES.len()],
    stale: [usize; AGES.len()],
}

impl Samples {
    fn join(&mut self, mut other: Self) {
        self.latency_ns.append(&mut other.latency_ns);
        for i in 0..AGES.len() {
            self.hits[i] += other.hits[i];
            self.stale[i] += other.stale[i];
        }
    }
    fn report(&mut self, seconds: f64, ages: &[usize]) -> Result<()> {
        let hits = self.hits.iter().sum::<usize>();
        let stale = self.stale.iter().sum::<usize>();
        let n = self.latency_ns.len();
        let retries = hits + stale;
        // 第一行单独交给服务端校验，不从服务端读取命中计数。
        println!("{hits} {stale}");
        self.latency_ns.sort_unstable();
        let us = |pct: usize| self.latency_ns[(n * pct).div_ceil(100) - 1] as f64 / 1000.;
        println!(
            "requests={n} req/s={:.1} end_to_end_us p50={:.1} p95={:.1} p99={:.1}",
            n as f64 / seconds,
            us(50),
            us(95),
            us(99)
        );
        println!("retries={retries} hits={hits} resync={stale} hit/retry={:.2}% resync/retry={:.2}% resync/all={:.2}%",
            100. * hits as f64 / retries as f64, 100. * stale as f64 / retries as f64, 100. * stale as f64 / n as f64);
        println!(
            "ages={ages:?} hits={:?} resync={:?}",
            &self.hits[..ages.len()],
            &self.stale[..ages.len()]
        );
        ensure!(self.hits[0] > 0, "missing replay");
        if ages.len() == AGES.len() {
            ensure!(self.stale[AGES.len() - 1] > 0, "missing eviction");
        }
        Ok(())
    }
}

async fn measure(client: Client, cfg: Config, blocks: &Registry, offset: usize) -> Result<Samples> {
    let mut samples = Samples::default();
    for round in 0..cfg.rounds {
        let reads = (0..CHUNKS).map(|i| (i, None));
        let retries = cfg
            .ages
            .iter()
            .enumerate()
            .map(|(slot, &age)| (CHUNKS - 1 - age, Some(slot)));
        for (i, retry) in reads.chain(retries) {
            let op = OpId((round * CHUNKS + i + 2) as u64);
            let t = Instant::now();
            let response = client
                .fetch(cfg.mode, op, pos(offset + i), None, blocks)
                .await;
            samples.latency_ns.push(t.elapsed().as_nanos() as u64);
            match response {
                Ok((_, _, view)) => {
                    ensure!(
                        view.scene().revision == (offset + i) as u64 + 1,
                        "wrong replay revision"
                    );
                    if let Some(slot) = retry {
                        samples.hits[slot] += 1;
                    }
                }
                Err(err) if RequestError::of(&err) == Some(RequestError::ResyncRequired) => {
                    let Some(slot) = retry else {
                        bail!("new read retired: {op:?}")
                    };
                    samples.stale[slot] += 1;
                }
                Err(err) => return Err(err),
            }
        }
    }
    Ok(samples)
}

// 子进程仅读取连接地址、公钥指纹与启动信号。全部测量经真实的加密网络连接完成。
async fn clients(cfg: Config) -> Result<()> {
    let mut hello = String::new();
    io::stdin().read_line(&mut hello)?;
    let (endpoint, pin) = hello
        .trim()
        .split_once(' ')
        .context("missing server address")?;
    let addr = endpoint.parse()?;
    let blocks = Arc::new(registry()?);
    let mut clients = Vec::new();
    for player in 1..=cfg.players {
        let c = Client::new(addr, Trust::Pinned(pin.to_owned()), [player as u8; 32]);
        let offset = if cfg.split { (player - 1) * CHUNKS } else { 0 };
        c.fetch(cfg.mode, OpId(1), pos(offset), None, blocks.as_ref())
            .await?;
        clients.push((c, offset));
    }
    println!("ready");
    io::stdout().flush()?;
    let mut go = String::new();
    io::stdin().read_line(&mut go)?;
    ensure!(go.trim() == "go", "server closed before measurement");
    // 若主进程被强制结束，控制管道会自动关闭，客户端无需等待所有网络超时。
    std::thread::spawn(|| {
        let mut unused = String::new();
        let _ = io::stdin().read_line(&mut unused);
        std::process::exit(1);
    });
    // 每位玩家一个线程，客户端与服务端分别使用 4 个异步工作线程。
    let gate = Arc::new(Barrier::new(cfg.players));
    let mut tasks = Vec::new();
    for (client, offset) in clients {
        let (gate, blocks) = (gate.clone(), blocks.clone());
        tasks.push(tokio::task::spawn_blocking(move || {
            let rt = tokio::runtime::Handle::current();
            gate.wait();
            let start = Instant::now();
            let result = rt.block_on(measure(client, cfg, &blocks, offset));
            (start, Instant::now(), result)
        }));
    }
    let mut span: Option<(Instant, Instant)> = None;
    let mut samples = Samples::default();
    for task in tasks {
        let (start, end, result) = task.await?;
        span = Some(match span {
            Some((first, last)) => (first.min(start), last.max(end)),
            None => (start, end),
        });
        samples.join(result?);
    }
    let (first, last) = span.expect("at least one player");
    samples.report((last - first).as_secs_f64(), cfg.ages)
}

#[tokio::main(worker_threads = 4)]
async fn main() -> Result<()> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let driver = args.first().is_some_and(|arg| arg == "--clients");
    if driver {
        args.remove(0);
    }
    ensure!(
        (4..=6).contains(&args.len()),
        "quic|tcp players rounds small|large|split [MiB [near]]"
    );
    let mode = match args[0].as_str() {
        "quic" => Mode::Quic,
        "tcp" => Mode::Tcp,
        _ => bail!("expected quic or tcp"),
    };
    let players: usize = args[1].parse()?;
    let rounds: usize = args[2].parse()?;
    let large = match args[3].as_str() {
        "small" => false,
        "large" | "split" => true,
        _ => bail!("expected small, large or split"),
    };
    let mib: usize = args.get(4).map_or(Ok(16), |s| s.parse())?;
    ensure!(
        (1..=64).contains(&players) && (1..=100_000).contains(&rounds) && (2..=256).contains(&mib)
    );
    let ages = match args.get(5).map(String::as_str) {
        Some("near") => &AGES[..4],
        None => &AGES[..],
        _ => bail!("expected near"),
    };
    let cfg = Config {
        mode,
        players,
        rounds,
        large,
        split: args[3] == "split",
        mib,
        ages,
    };
    if driver {
        clients(cfg).await
    } else {
        server::run(cfg, &args).await
    }
}
