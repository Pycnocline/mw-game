//! `Sites` 的增量快照必须与完整快照逐项一致，批量通知在多线程下顺序确定。

use mw_runtime::sites::{Site, SiteViews, Sites, SitesChanged};
use mw_runtime::{
    BlockPos, BuildError, Builder, Context, MemoryStore, Module, ModuleSet, RawCmd, RegionGrid,
    Stage, System, Wake, World, WorldConfig,
};
use std::num::NonZeroU64;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct Tick {
    n: u64,
    period: u64,
}

impl Site for Tick {
    const ID: &'static str = "base:tick";
    type View = u64;
    fn place(args: &[&str]) -> Result<Self, String> {
        Ok(Self {
            n: 0,
            period: args[0].parse().map_err(|_| "period")?,
        })
    }
    fn edit(&mut self, _: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        self.n += args
            .first()
            .and_then(|a| a.parse::<u64>().ok())
            .ok_or("n")?;
        Ok(vec![])
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(self.period)
    }
    fn advance(&mut self, _: u64, to: u64, _: u64) -> bool {
        if to % 3 == 0 {
            return false;
        }
        self.n += 1;
        true
    }
    fn view(&self) -> u64 {
        self.n
    }
    fn encode(&self) -> Vec<u8> {
        [self.n.to_le_bytes(), self.period.to_le_bytes()].concat()
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        Ok(Self {
            n: u64::from_le_bytes(b[..8].try_into().map_err(|_| "len")?),
            period: u64::from_le_bytes(b[8..16].try_into().map_err(|_| "len")?),
        })
    }
}

type Log = Arc<Mutex<Vec<Vec<(u64, BlockPos)>>>>;

#[derive(Clone)]
struct Mod(Option<RegionGrid>, Log);
impl Module for Mod {
    fn id(&self) -> &'static str {
        "base:ticks"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut s = Sites::<Tick>::new(b.seed());
        if let Some(g) = self.0 {
            s = s.sharded(g, 1);
        }
        b.system(s)?;
        b.system(Watch(self.1.clone()))
    }
}

#[derive(Clone)]
struct Watch(Log);
impl System for Watch {
    type Snapshot = ();
    fn name(&self) -> &'static str {
        "base:tick_watch"
    }
    fn stage(&self) -> Stage {
        Stage::PostSim
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        for (_, batch) in ctx.events::<SitesChanged>() {
            assert_eq!(batch.system, "base:tick");
            assert!(!batch.changes.is_empty());
            let list: Vec<_> = batch.changes.iter().map(|c| (c.at_ms, c.pos)).collect();
            assert!(list.windows(2).all(|w| w[0] < w[1]), "批内须严格升序");
            self.0.lock().unwrap().push(list);
        }
        Wake::EveryTick
    }
    fn snapshot(&self) {}
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(self.clone())
    }
}

fn build(grid: Option<RegionGrid>, threads: usize) -> (World, Log) {
    let log = Log::default();
    let mut set = ModuleSet::new();
    set.add(Mod(grid, log.clone()));
    let cfg = WorldConfig {
        tick_ms: 50,
        threads,
        seed: 3,
    };
    (set.build(cfg).unwrap(), log)
}

fn run(w: &mut World, op: u64, text: String) -> Result<(), String> {
    let expected_revision = w.revision("base:tick").unwrap();
    w.submit(RawCmd {
        player: 1,
        op,
        expected_revision,
        target: "base:tick".into(),
        payload: text.into_bytes(),
    })
    .map(|_| ())
    .map_err(|e| format!("{e:?}"))
}

fn published(w: &World) -> SiteViews<u64> {
    w.snapshot::<SiteViews<u64>>().unwrap().1.clone()
}

/// 存读档后的新世界首次发布走完整快照，作为对照。
fn full(w: &mut World, grid: Option<RegionGrid>) -> SiteViews<u64> {
    let mut s = MemoryStore::default();
    w.save(&mut s).unwrap();
    let (mut fresh, _) = build(grid, 1);
    fresh.load(&mut s).unwrap();
    published(&fresh)
}

fn scenario(grid: Option<RegionGrid>, threads: usize) -> (u64, Vec<Vec<(u64, BlockPos)>>) {
    let (mut w, log) = build(grid, threads);
    let mut op = 0;
    let mut next = || {
        op += 1;
        op
    };
    for i in 0..60i32 {
        let (x, z) = ((i * 29) % 257 - 128, (i * 43) % 257 - 128);
        let n = next();
        run(
            &mut w,
            n,
            format!("place {x} {} {z} {}", i % 4, 50 * (1 + i as u64 % 3)),
        )
        .unwrap();
    }
    for round in 0..12i32 {
        w.advance(100).unwrap();
        // 编辑、拆除与被拒绝的命令混合，每步后增量结果必须等于完整快照。
        let (x, z) = ((round * 29) % 257 - 128, (round * 43) % 257 - 128);
        let n = next();
        let _ = run(&mut w, n, format!("bump {x} {} {z} 5", round % 4));
        let n = next();
        let _ = run(
            &mut w,
            n,
            format!(
                "dismantle {} {} {}",
                ((round + 3) * 29) % 257 - 128,
                (round + 3) % 4,
                ((round + 3) * 43) % 257 - 128
            ),
        );
        let n = next();
        assert!(run(&mut w, n, "bump 1000 0 1000 1".into()).is_err());
        let n = next();
        let _ = run(
            &mut w,
            n,
            format!("place {} 9 {} 50", round * 7 - 40, round * 5),
        );
        assert_eq!(published(&w), full(&mut w, grid), "第 {round} 轮");
    }
    let events = log.lock().unwrap().clone();
    (w.digest(), events)
}

#[test]
fn refresh_matches_full_snapshot_and_batches_are_thread_independent() {
    let (base_digest, base_log) = scenario(None, 1);
    assert!(!base_log.is_empty());
    for (grid, threads) in [
        (None, 4),
        (Some(RegionGrid::new(0)), 1),
        (Some(RegionGrid::new(0)), 2),
        (Some(RegionGrid::new(0)), 4),
    ] {
        let (digest, log) = scenario(grid, threads);
        assert_eq!(digest, base_digest, "{threads} 线程");
        assert_eq!(log, base_log, "{threads} 线程");
    }
}

struct Only;
impl Module for Only {
    fn id(&self) -> &'static str {
        "base:only"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Sites::<Tick>::new(b.seed()))
    }
}

#[test]
fn one_batch_counts_once_in_dropped_events() {
    // 没有订阅者时，同一拍的大批变化只算一条被丢弃的事件。
    let mut set = ModuleSet::new();
    set.add(Only);
    let mut w = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            seed: 3,
        })
        .unwrap();
    for i in 0..30i32 {
        run(&mut w, i as u64 + 1, format!("place {i} 0 0 50")).unwrap();
    }
    w.advance(200).unwrap();
    // 四拍至多四条批量通知，而不是 30 个站点 × 4 拍。
    let dropped = w.dropped_events();
    assert!((1..=4).contains(&dropped), "{dropped}");
}
