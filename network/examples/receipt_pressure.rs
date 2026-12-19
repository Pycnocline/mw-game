//! 全服预算已满时的回执提交。每次计时含准入、提交和淘汰，不含请求构造和核对。
//! 在 network 目录运行 cargo run --locked --release --example receipt_pressure -- 32768
//! 参数是每个场景的提交次数。比较基线时，除吞吐与延迟外的各列都应保持一致。
use anyhow::{ensure, Result};
use mw_session::{digest, Admit, Digest, LedgerConfig, OpId, OpTable, PlayerId, ReceiptLedger};
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::time::Instant;

const WINDOW: usize = 16;

#[derive(Clone, Copy)]
enum Trace {
    RoundRobin,
    Seeded,
}

impl Trace {
    fn charge(self, i: usize) -> usize {
        match self {
            Self::RoundRobin => 256,
            Self::Seeded => 192 + 32 * (i % 5),
        }
    }

    fn index(self, step: usize, seed: &mut u64, players: usize) -> usize {
        match self {
            Self::RoundRobin => step % players,
            Self::Seeded => {
                *seed ^= *seed << 13;
                *seed ^= *seed >> 7;
                *seed ^= *seed << 17;
                (*seed >> 32) as usize % players
            }
        }
    }
}

// 每名玩家的单条费用固定，操作连续递增。独立按保留条数推导应有下界和用量。
struct Account {
    charge: usize,
    kept: usize,
    submitted: u64,
}

impl Account {
    fn bytes(&self) -> usize {
        self.kept * self.charge
    }

    fn request(&mut self, i: usize, overhead: usize) -> Request {
        self.submitted += 1;
        let player = PlayerId(i as u64 + 1);
        let mut data = vec![0; self.charge - overhead];
        data[..8].copy_from_slice(&player.0.to_le_bytes());
        data[8..16].copy_from_slice(&self.submitted.to_le_bytes());
        Request(player, OpId(self.submitted), digest(&data), data)
    }
}

struct Request(PlayerId, OpId, Digest, Vec<u8>);

impl Request {
    fn apply(self, table: &mut OpTable) {
        let Self(player, op, d, data) = self;
        assert_eq!(table.admit(player, op, d), Admit::New);
        table.commit(player, op, data).unwrap();
    }
}

fn measure(players: usize, trace: Trace, steps: usize) {
    // 预热到每人 8 或 9 条，恰好填满全服预算。个人预算和条数窗口都留有余量。
    let mut accounts: Vec<_> = (0..players)
        .map(|i| Account {
            charge: trace.charge(i),
            kept: 8 + i % 2,
            submitted: 0,
        })
        .collect();
    let limit = accounts.iter().map(Account::bytes).sum();
    let cfg = LedgerConfig {
        total: limit,
        ..LedgerConfig::default()
    };
    let ledger = ReceiptLedger::new(cfg);
    let mut table = OpTable::with_ledger(WINDOW, ledger.clone(), 0);
    let mut usage = BTreeSet::new();
    for (i, a) in accounts.iter_mut().enumerate() {
        usage.insert((a.bytes(), Reverse(i)));
        for _ in 0..a.kept {
            a.request(i, cfg.entry_overhead).apply(&mut table);
        }
    }
    let before = ledger.stats();
    assert_eq!(before.bytes, limit);
    assert_eq!(before.evictions, 0);

    // 先生成确定性输入并模拟全服压力。并列时最小玩家号先退役。
    let mut seed = 0x5e8c_71ab_2209_f431;
    let mut requests = Vec::with_capacity(steps);
    let (mut expected, mut removed, mut ties) = (limit, 0u64, 0usize);
    for step in 0..steps {
        let i = trace.index(step, &mut seed, players);
        let a = &mut accounts[i];
        requests.push(a.request(i, cfg.entry_overhead));
        assert!(usage.remove(&(a.bytes(), Reverse(i))));
        assert!(a.kept < WINDOW, "window would mask byte pressure");
        a.kept += 1;
        expected += a.charge;
        usage.insert((a.bytes(), Reverse(i)));
        while expected > limit {
            let (max, Reverse(j)) = usage.pop_last().unwrap();
            if usage.last().is_some_and(|entry| entry.0 == max) {
                ties += 1;
            }
            let victim = &mut accounts[j];
            victim.kept -= 1;
            expected -= victim.charge;
            removed += 1;
            usage.insert((victim.bytes(), Reverse(j)));
        }
    }

    let mut times = Vec::with_capacity(steps);
    let start = Instant::now();
    for request in requests {
        let t = Instant::now();
        request.apply(&mut table);
        times.push(t.elapsed().as_nanos() as u64);
    }
    let elapsed = start.elapsed().as_secs_f64();
    let after = ledger.stats();
    assert_eq!(after.inserts - before.inserts, steps as u64);
    assert_eq!(after.evictions - before.evictions, removed);
    assert_eq!(after.bytes, expected);
    assert_eq!(after.max_player_bytes, usage.last().unwrap().0);

    let mut floors = Vec::with_capacity(players * 8);
    for (i, a) in accounts.iter().enumerate() {
        let p = PlayerId(i as u64 + 1);
        let first = table.floor(p);
        assert_eq!(first, OpId(1 + a.submitted - a.kept as u64));
        assert_eq!(ledger.player_bytes(p), a.bytes());
        floors.extend(first.0.to_le_bytes());
    }
    let snapshot = Instant::now();
    let saved = table.to_bytes();
    let snapshot_ns = snapshot.elapsed().as_nanos();
    times.sort_unstable();
    let pct = |n: usize| times[(steps * n).div_ceil(100) - 1];
    let name = match trace {
        Trace::RoundRobin => "round_robin",
        Trace::Seeded => "seeded",
    };
    println!(
        "{name},{players},{steps},{:.0},{},{},{},{snapshot_ns},{removed},{ties},{limit},{},{},{:016x},{:016x}",
        steps as f64 / elapsed,
        pct(50),
        pct(95),
        pct(99),
        after.bytes,
        saved.len(),
        digest(&floors).0,
        digest(&saved).0,
    );
}

fn main() -> Result<()> {
    let steps: usize = std::env::args().nth(1).map_or(Ok(32_768), |s| s.parse())?;
    ensure!((1..=250_000).contains(&steps), "expected 1..=250000 steps");
    println!("trace,players,steps,requests_s,p50_ns,p95_ns,p99_ns,save_ns,evictions,tied_evictions,limit_B,bytes,save_B,floor_digest,save_digest");
    for players in [32, 256, 1024, 4096] {
        for trace in [Trace::RoundRobin, Trace::Seeded] {
            measure(players, trace, steps);
        }
    }
    Ok(())
}
