//! 进程内的账本压力测试，不含网络、鉴权、编码、外层服务锁或玩家思考时间。
//! 在 network 目录运行 cargo run --locked --release --example receipt_contention -- 5000
//! 每线程一个玩家和独立的两张操作表。对照组每玩家独享账本，实验组共享账本。
//! 两组还会有索引规模和缓存局部性的差异。直接观察竞争请看失败的 try_lock 和等待时间。
use anyhow::{ensure, Result};
use mw_session::{Admit, Digest, LedgerConfig, OpId, OpTable, PlayerId, ReceiptLedger};
use std::sync::{Arc, Barrier, OnceLock};
use std::time::Instant;

const WARM: u64 = 128;
const SCENES: u64 = 6;
const REQUESTS: usize = SCENES as usize + 5;

fn nanos() -> u64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

struct Player {
    id: PlayerId,
    scene: OpTable,
    command: OpTable,
    snapshots: Vec<Arc<[u8]>>,
    samples: Vec<u64>,
}

impl Player {
    fn warm(id: u64, ledger: &Arc<ReceiptLedger>, rounds: usize) -> Self {
        // 每个玩家循环读取八份独立的不可变发布，计时区间只复制引用。
        let mut p = Self {
            id: PlayerId(id),
            scene: OpTable::with_ledger(16, ledger.clone(), 0),
            command: OpTable::with_ledger(128, ledger.clone(), 1),
            snapshots: (0..8u8).map(|i| Arc::from(vec![i; 64 << 10])).collect(),
            samples: Vec::with_capacity(rounds * REQUESTS),
        };
        for n in 1..=WARM {
            p.read_scene(n);
            p.write_command(n);
        }
        p
    }

    fn read_scene(&mut self, n: u64) {
        let op = OpId(n);
        assert_eq!(self.scene.admit(self.id, op, Digest(n)), Admit::New);
        let i = n as usize % self.snapshots.len();
        self.scene
            .commit_shared(
                self.id,
                op,
                n.to_le_bytes().to_vec(),
                self.snapshots[i].clone(),
            )
            .unwrap();
    }

    fn write_command(&mut self, n: u64) {
        let op = OpId(n);
        assert_eq!(self.command.admit(self.id, op, Digest(n)), Admit::New);
        let mut result = vec![0; 28];
        result[..8].copy_from_slice(&n.to_le_bytes());
        result[8..16].copy_from_slice(&self.id.0.to_le_bytes());
        self.command.commit(self.id, op, result).unwrap();
    }

    fn sample(&mut self, request: impl FnOnce(&mut Self)) {
        let start = nanos();
        request(self);
        self.samples.push(nanos() - start);
    }

    fn run(&mut self, barrier: &Barrier, rounds: usize) -> (Instant, Instant) {
        barrier.wait();
        let start = Instant::now();
        for round in 1..=rounds as u64 {
            let last = WARM + round * SCENES;
            for n in last - SCENES + 1..=last {
                self.sample(|p| p.read_scene(n));
            }
            let cmd = WARM + round;
            self.sample(|p| p.write_command(cmd));
            // 重试最新、最旧的有效场景操作，再重试刚退出 16 条窗口的操作。
            for n in [last, last - 15] {
                self.sample(|p| {
                    let Admit::Replay(r) = p.scene.admit(p.id, OpId(n), Digest(n)) else {
                        panic!("missing scene replay");
                    };
                    assert_eq!(r.head(), &n.to_le_bytes());
                    let i = n as usize % p.snapshots.len();
                    assert!(Arc::ptr_eq(r.body(), &p.snapshots[i]));
                });
            }
            self.sample(|p| {
                let n = last - 16;
                assert_eq!(
                    p.scene.admit(p.id, OpId(n), Digest(n)),
                    Admit::Stale { floor: OpId(n + 1) }
                );
            });
            self.sample(|p| {
                let Admit::Replay(r) = p.command.admit(p.id, OpId(cmd), Digest(cmd)) else {
                    panic!("missing command replay");
                };
                assert_eq!(&r.head()[..8], &cmd.to_le_bytes());
            });
        }
        (start, Instant::now())
    }
}

fn measure(threads: usize, rounds: usize, shared: bool) {
    let count = if shared { 1 } else { threads };
    let ledgers: Vec<_> = (0..count)
        .map(|_| ReceiptLedger::with_clock(LedgerConfig::default(), nanos))
        .collect();
    let mut players: Vec<_> = (0..threads)
        .map(|i| Player::warm(i as u64 + 1, &ledgers[i % count], rounds))
        .collect();
    let before: Vec<_> = ledgers.iter().map(|ledger| ledger.stats()).collect();
    let barrier = &Barrier::new(threads);
    let spans = std::thread::scope(|scope| {
        let workers: Vec<_> = players
            .iter_mut()
            .map(|p| scope.spawn(move || p.run(barrier, rounds)))
            .collect();
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .collect::<Vec<_>>()
    });
    let start = spans.iter().map(|t| t.0).min().unwrap();
    let end = spans.iter().map(|t| t.1).max().unwrap();
    let elapsed = (end - start).as_secs_f64();

    // 排除预热。锁计数只覆盖账本。预热、生成测试数据和销毁表均不计时。
    let (mut locks, mut contended, mut wait_ns, mut hits, mut stale) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    for (ledger, prior) in ledgers.iter().zip(before) {
        let after = ledger.stats();
        locks += after.locks - prior.locks;
        contended += after.contended - prior.contended;
        wait_ns += after.wait_ns - prior.wait_ns;
        hits += after.hits - prior.hits;
        stale += after.stale - prior.stale;
    }
    let total_rounds = (threads * rounds) as u64;
    assert_eq!(hits, total_rounds * 3);
    assert_eq!(stale, total_rounds);
    let mut samples: Vec<_> = players.into_iter().flat_map(|p| p.samples).collect();
    samples.sort_unstable();
    let n = samples.len();
    assert_eq!(n, threads * rounds * REQUESTS);
    let pct = |p: usize| samples[(n * p).div_ceil(100) - 1];
    let mode = if shared { "shared" } else { "per_player" };
    println!(
        "{mode},{threads},{n},{:.0},{},{},{},{},{},{:.3},{},{}",
        n as f64 / elapsed,
        pct(50),
        pct(95),
        pct(99),
        locks,
        contended,
        100.0 * contended as f64 / locks as f64,
        wait_ns,
        wait_ns / contended.max(1),
    );
}

fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("capacity") {
        capacity();
        return Ok(());
    }
    let rounds: usize = std::env::args().nth(1).map_or(Ok(5000), |s| s.parse())?;
    ensure!(
        (1..=100_000).contains(&rounds),
        "expected 1..=100000 rounds per player"
    );
    nanos();
    println!("ledger,threads,requests,requests_s,p50_ns,p95_ns,p99_ns,locks,try_lock_failures,contended_pct,wait_ns,mean_wait_per_failure_ns");
    for threads in [1, 2, 4, 8] {
        measure(threads, rounds, false);
        measure(threads, rounds, true);
    }
    Ok(())
}

// 全服预算压力。按操作号轮转每位玩家，分离同区观察与分散探索。
// 每个批次只有 21 次新读取，随后在同一个历史窗口上探测重试，不插入补读。
fn capacity() {
    const AGES: [u64; 11] = [0, 1, 3, 7, 11, 12, 13, 14, 15, 16, 20];
    println!("players,shared,MiB,charge_B,retries,hits,resync,shares,bytes,player_max_B");
    for (count, shared) in [(1, false), (8, false), (32, false), (32, true)] {
        for mib in [16, 32] {
            for charge in [4096, 1_232_487, 4 * (1 << 20) + 48 + 128] {
                let ledger = ReceiptLedger::new(LedgerConfig {
                    per_player: mib << 20,
                    ..Default::default()
                });
                let mut scene = OpTable::with_ledger(16, ledger.clone(), 0);
                for op in 1u64..=21 {
                    let mut common = None;
                    for n in 1..=count {
                        let p = PlayerId(n);
                        let body = || Arc::<[u8]>::from(vec![op as u8; charge - 128]);
                        let data = if shared {
                            common.get_or_insert_with(body).clone()
                        } else {
                            body()
                        };
                        assert_eq!(scene.admit(p, OpId(op), Digest(op)), Admit::New);
                        scene.commit_shared(p, OpId(op), vec![0; 80], data).unwrap();
                    }
                }
                for n in 1..=count {
                    for age in AGES {
                        let op = 21 - age;
                        match scene.admit(PlayerId(n), OpId(op), Digest(op)) {
                            Admit::Replay(r) => assert_eq!(r.body()[0], op as u8),
                            Admit::Stale { .. } => (),
                            _ => panic!("lost deduplication"),
                        }
                    }
                }
                let s = ledger.stats();
                assert_eq!(s.hits + s.stale, count * AGES.len() as u64);
                assert!(s.max_player_bytes <= mib << 20 && s.bytes <= 256 << 20);
                println!(
                    "{count},{shared},{mib},{charge},{},{},{},{},{},{}",
                    s.hits + s.stale,
                    s.hits,
                    s.stale,
                    s.shares,
                    s.bytes,
                    s.max_player_bytes
                );
            }
        }
    }
}
