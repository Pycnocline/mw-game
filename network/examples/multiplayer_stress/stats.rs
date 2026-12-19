//! 压测统计、RSS 采样与演示世界构造辅助。

use anyhow::Result;
use mw_mod_drops::DropsModule;
use mw_network::{
    authority::{hash_ticket, AuthorityGrants},
    RequestError,
};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::{path::Path, time::Duration};

pub(super) const POS: ChunkPos = ChunkPos::new(0, 0, 0);

#[derive(Default)]
pub(super) struct Stats {
    samples_us: Vec<u64>,
    pub(super) busy: u64,
    pub(super) timeout: u64,
    pub(super) other_err: u64,
}

impl Stats {
    pub(super) fn record<T>(&mut self, elapsed: Duration, res: Result<T>) {
        match res {
            Ok(_) => self.samples_us.push(elapsed.as_micros() as u64),
            Err(err) => match RequestError::of(&err) {
                Some(RequestError::Busy) => self.busy += 1,
                Some(RequestError::Timeout) => self.timeout += 1,
                _ => self.other_err += 1,
            },
        }
    }

    pub(super) fn merge(&mut self, mut other: Self) {
        self.samples_us.append(&mut other.samples_us);
        self.busy += other.busy;
        self.timeout += other.timeout;
        self.other_err += other.other_err;
    }

    pub(super) fn report(&mut self, label: &str, wall: Duration, conns: u64, rss_kb: (u64, u64)) {
        self.samples_us.sort_unstable();
        let n = self.samples_us.len();
        let pct = |p: f64| {
            if n > 0 {
                self.samples_us[((n - 1) as f64 * p).round() as usize] as f64 / 1000.0
            } else {
                0.0
            }
        };
        let tps = n as f64 / wall.as_secs_f64().max(1e-9);
        println!(
            "{label}: ok={n} busy={} timeout={} err={} wall={:.2}s tps={tps:.1}/s \
             p50={:.3}ms p95={:.3}ms p99={:.3}ms max={:.3}ms conns={conns} rss={:.1}->{:.1}MiB",
            self.busy,
            self.timeout,
            self.other_err,
            wall.as_secs_f64(),
            pct(0.50),
            pct(0.95),
            pct(0.99),
            pct(1.0),
            rss_kb.0 as f64 / 1024.0,
            rss_kb.1 as f64 / 1024.0,
        );
    }
}

pub(super) fn vm_rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
        })
        .unwrap_or(0)
}

pub(super) fn make_registry() -> Registry {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    blocks
}

pub(super) fn create_save(dir: &Path) -> Result<()> {
    let blocks = make_registry();
    let meta = WorldMeta {
        records: [("items.names".into(), "base:copper".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(2));
    store.put(POS, &chunk);
    store.flush()?;
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    modules
        .build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    Ok(())
}

pub(super) fn make_tickets(count: usize) -> (Vec<[u8; 32]>, AuthorityGrants) {
    let mut tickets = Vec::with_capacity(count);
    let mut grants = AuthorityGrants::new();
    for i in 0..count {
        let mut ticket = [0u8; 32];
        ticket[..8].copy_from_slice(&((i + 1) as u64).to_le_bytes());
        ticket[31] = 0xA5;
        grants
            .grant(hash_ticket(&ticket), PlayerId((i + 1) as u64), 1, POS)
            .unwrap();
        tickets.push(ticket);
    }
    (tickets, grants)
}
