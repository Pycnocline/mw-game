//! 独立服务端。控制管道只协调预热与结束，客户端计算自己的时延、命中与重同步次数。
use super::{pos, registry, Config, CHUNKS};
use anyhow::{ensure, Context, Result};
use mw_network::{
    identity::Identity,
    sync::{Entity, Publication, Scene, SyncService},
    Limits, Server,
};
use mw_session::{LedgerConfig, PlayerId, ReceiptLedger};
use mw_world::{BlockId, Chunk, LocalPos, NameTable, Registry};
use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

const MIB: usize = 1 << 20;

// 两档都经真实编码器发布。大场景放大物品表和公开实体载荷，专测字节限额先于条数窗口触发。
fn publications(registry: &Registry, large: bool, chunks: usize) -> Result<Vec<Publication>> {
    let (item_count, count, size) = if large {
        (8192, 240, 4096)
    } else {
        (64, 32, 64)
    };
    let blocks = Arc::new(NameTable::from_registry(registry));
    let items = Arc::new(NameTable::from_names(
        (0..item_count)
            .map(|i| format!("bench:machine_component_{i:05}"))
            .collect(),
    ));
    let mut world = Vec::new();
    for i in 0..chunks {
        let mut chunk = Chunk::default();
        for cell in 0..256 {
            chunk.set(LocalPos::from_index(cell), BlockId(1));
        }
        let entities = (0..count)
            .map(|n| {
                let entity = Entity {
                    kind: 2,
                    pos: [i as i32 * 16000 + 1000 * (n % 16), 1000, 1000 * (n / 16)],
                    data: vec![n as u8; size],
                };
                ((256 * i) as u64 + n as u64 + 1, entity)
            })
            .collect();
        let scene = Scene {
            pos: pos(i),
            revision: i as u64 + 1,
            chunk,
            entities,
            tones: None,
        };
        world.push(Publication::new_with_items(
            scene,
            blocks.clone(),
            items.clone(),
        )?);
    }
    Ok(world)
}

// 无论初始化、握手、采样或校验在哪一步退出，都回收负载进程。
struct Driver(Child);

impl Drop for Driver {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(super) async fn run(cfg: Config, args: &[String]) -> Result<()> {
    let Config {
        mode,
        players,
        rounds,
        large,
        mib,
        ..
    } = cfg;
    let ledger = ReceiptLedger::new(LedgerConfig {
        per_player: mib * MIB,
        ..Default::default()
    });
    let chunks = if cfg.split { players * CHUNKS } else { CHUNKS };
    let world = publications(&registry()?, large, chunks)?;
    // 独立读取发布集本身的驻留规模，避免把全量场景和回复窗口混为一谈。
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    if let Some(rss) = status.lines().find(|line| line.starts_with("VmRSS:")) {
        println!("published before accepting clients {rss}");
    }
    let reads = Arc::new(AtomicU64::new(0));
    let counter = reads.clone();
    let service = SyncService::with_ledger(
        move |ticket, p| {
            let id = ticket[0];
            (id > 0
                && id as usize <= players
                && *ticket == [id; 32]
                && p.y == 0
                && p.z == 0
                && (0..chunks as i32).contains(&p.x)
                && (!cfg.split || p.x as usize / CHUNKS + 1 == id as usize))
                .then_some((PlayerId(u64::from(id)), 1))
        },
        move |_, p| {
            counter.fetch_add(1, Ordering::Relaxed);
            world.get(p.x as usize).cloned()
        },
        ledger.clone(),
    );
    let scene_locks = service.lock_metrics();
    let replies = service.reply_metrics();
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, mode, &id)
        .await?
        .with_limits(Limits {
            peer_connections: 128,
            peer_requests: 128,
            ..Limits::default()
        })?
        .with_sync(service);
    let (addr, stop) = (server.local_addr(), server.shutdown_handle());
    let run = tokio::spawn(server.run());
    let mut driver = Driver(
        Command::new(std::env::current_exe()?)
            .arg("--clients")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut input = driver.0.stdin.take().context("client stdin")?;
    let mut output = BufReader::new(driver.0.stdout.take().context("client stdout")?);
    writeln!(input, "{addr} {}", id.fingerprint())?;
    let mut ready = String::new();
    output.read_line(&mut ready)?;
    ensure!(ready.trim() == "ready", "client warmup failed");
    let before = replies.outcomes();
    let prior_shares = ledger.shared_hits();
    let prior_evictions = ledger.evictions();
    let warm_charge = ledger.player_bytes(PlayerId(1));
    let (locks, contended, wait) = scene_locks.snapshot();
    println!("mode={mode:?} players={players} rounds={rounds} scene={} MiB/player={mib} warm_charge_B/player={}",args[3],warm_charge);
    writeln!(input, "go")?;
    let mut report = String::new();
    output.read_to_string(&mut report)?;
    ensure!(driver.0.wait()?.success(), "client measurement failed");
    // 关机释放操作表前记录常驻字节和锁次数，发送中的引用则在所有连接收尾后核对。
    let after = replies.outcomes();
    let max_player = (1..=players as u64)
        .map(|id| ledger.player_bytes(PlayerId(id)))
        .max()
        .unwrap();
    let total = ledger.total_bytes();
    let shares = ledger.shared_hits() - prior_shares;
    let evictions = ledger.evictions() - prior_evictions;
    ensure!(
        max_player <= mib * MIB && total <= LedgerConfig::default().total,
        "receipt budget exceeded"
    );
    let (locks_end, contended_end, wait_end) = scene_locks.snapshot();
    stop.trigger();
    run.await??;
    let (counts, lines) = report.split_once('\n').context("client report")?;
    let (hits, stale) = counts.trim().split_once(' ').context("client counters")?;
    let (hits, stale) = (hits.parse::<u64>()?, stale.parse::<u64>()?);
    ensure!(
        hits + stale == (players * rounds * cfg.ages.len()) as u64,
        "missing retry results"
    );
    ensure!(
        after.1 - before.1 == hits && after.2 - before.2 == stale,
        "server and client disagree on retry outcomes"
    );
    ensure!(
        reads.load(Ordering::Relaxed) == (players * (1 + rounds * CHUNKS)) as u64,
        "a retry read the scene source"
    );
    print!("{lines}");
    println!(
        "scene_locks={} contended={} wait_ns={}",
        locks_end - locks,
        contended_end - contended,
        wait_end - wait
    );
    let inserts = after.0 - before.0;
    ensure!(
        inserts == (players * rounds * CHUNKS) as u64 && shares <= inserts,
        "invalid sharing counters"
    );
    println!("resident_charge_B={total} max_player_B={max_player} shares={shares} inserts={inserts} budget_evictions={evictions}");
    let (current, peak) = replies.snapshot();
    println!(
        "shares/inserts={:.2}% in_flight_B={current} peak_in_flight_B={peak}",
        100. * shares as f64 / inserts as f64
    );
    ensure!(current == 0 && peak > 0, "invalid in-flight reply counters");
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let hwm = status
        .lines()
        .find(|line| line.starts_with("VmHWM:"))
        .unwrap_or("VmHWM: unavailable");
    println!("server {hwm}");
    Ok(())
}
