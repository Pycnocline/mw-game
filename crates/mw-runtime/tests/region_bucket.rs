//! 分桶 Sites 与平面 Sites 的逐字节存档、事件顺序、恢复逾期钳制与多线程一致性校验。

use mw_runtime::sites::{Site, Sites, SitesChanged};
use mw_runtime::{
    BlockPos, BuildError, Builder, Context, MemoryStore, Module, ModuleSet, RawCmd, RegionGrid,
    Stage, System, Wake, World, WorldConfig,
};
use std::num::NonZeroU64;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct Mill {
    acc: u64,
    period: u64,
}

impl Site for Mill {
    const ID: &'static str = "base:mill";
    type View = u64;
    fn place(args: &[&str]) -> Result<Self, String> {
        Ok(Self {
            acc: 1,
            period: args[0].parse().map_err(|_| "period")?,
        })
    }
    fn edit(&mut self, _: &str, _: &[&str]) -> Result<Vec<u8>, String> {
        Ok(vec![])
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(self.period)
    }
    fn advance(&mut self, from: u64, to: u64, seed: u64) -> bool {
        let mut h = self.acc ^ seed ^ to ^ from.rotate_left(7);
        for _ in 0..50 {
            h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(13) ^ 0xA5;
        }
        self.acc = h;
        h % 3 != 0
    }
    fn view(&self) -> u64 {
        self.acc
    }
    fn encode(&self) -> Vec<u8> {
        [self.acc.to_le_bytes(), self.period.to_le_bytes()].concat()
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        Ok(Self {
            acc: u64::from_le_bytes(b[..8].try_into().map_err(|_| "len")?),
            period: u64::from_le_bytes(b[8..16].try_into().map_err(|_| "len")?),
        })
    }
}

struct MillMod(Option<(RegionGrid, usize)>);
impl Module for MillMod {
    fn id(&self) -> &'static str {
        "base:mills"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut s = Sites::<Mill>::new(b.seed());
        if let Some((g, n)) = self.0 {
            s = s.sharded(g, n);
        }
        b.system(s)
    }
}

#[derive(Clone)]
struct Watch(Arc<Mutex<Vec<(u64, BlockPos)>>>);
impl System for Watch {
    type Snapshot = ();
    fn name(&self) -> &'static str {
        "base:watch"
    }
    fn stage(&self) -> Stage {
        Stage::PostSim
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut log = self.0.lock().unwrap();
        for (_, batch) in ctx.events::<SitesChanged>() {
            log.extend(batch.changes.iter().map(|c| (c.at_ms, c.pos)));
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
impl Module for Watch {
    fn id(&self) -> &'static str {
        "base:watch"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.clone())
    }
}

fn watched(shard: Option<(RegionGrid, usize)>, threads: usize) -> (World, Watch) {
    let w = Watch(Arc::new(Mutex::new(Vec::new())));
    let mut set = ModuleSet::new();
    set.add(MillMod(shard));
    set.add(w.clone());
    let cfg = WorldConfig {
        tick_ms: 50,
        threads,
        seed: 7,
    };
    (set.build(cfg).unwrap(), w)
}

fn fill_mills(w: &mut World) {
    for (op, i) in (1u64..).zip(0..200i32) {
        let (x, z) = ((i * 29) % 257 - 128, (i * 43) % 257 - 128);
        let expected_revision = w.revision("base:mill").unwrap();
        let payload = format!("place {x} {} {z} {}", i % 5, 50 * (1 + i as u64 % 4)).into_bytes();
        w.submit(RawCmd {
            player: 1,
            op,
            expected_revision,
            target: "base:mill".into(),
            payload,
        })
        .unwrap();
    }
}

fn save_of(w: &mut World) -> MemoryStore {
    let mut s = MemoryStore::default();
    w.save(&mut s).unwrap();
    s
}

#[test]
fn bucketed_matches_flat_save_events_and_resumed_clamping() {
    let (mut flat, fev) = watched(None, 1);
    fill_mills(&mut flat);
    let mut base_save = save_of(&mut flat);
    for _ in 0..4 {
        flat.advance(250).unwrap();
    }
    let (after_save, base_digest) = (save_of(&mut flat), flat.digest());
    let base_events = fev.0.lock().unwrap().clone();
    assert!(!base_events.is_empty());
    assert!(base_events.windows(2).all(|w| w[0] <= w[1]));

    let cfg = WorldConfig {
        tick_ms: 50,
        threads: 1,
        seed: 7,
    };
    let mut late = ModuleSet::new().build(cfg).unwrap();
    late.load(&mut base_save).unwrap();
    late.advance(10_000).unwrap();
    let mut late_save = base_save.clone();
    late.save(&mut late_save).unwrap();

    let (mut flat_r, frev) = watched(None, 1);
    flat_r.load(&mut late_save).unwrap();
    let flat_r_pre_save = save_of(&mut flat_r);
    let clamped_at = flat_r.now_ms() + 1;
    flat_r.step().unwrap();
    let (flat_r_digest, flat_r_save) = (flat_r.digest(), save_of(&mut flat_r));
    let flat_r_events = frev.0.lock().unwrap().clone();
    assert!(!flat_r_events.is_empty());
    assert!(
        flat_r_events.iter().all(|&(t, _)| t == clamped_at),
        "expected {clamped_at}, got {:?}",
        &flat_r_events[..flat_r_events.len().min(5)]
    );

    for (min_due, threads) in [(1, 1), (1, 2), (1, 4), (1, 8), (9999, 2)] {
        let (mut br, brev) = watched(Some((RegionGrid::new(0), min_due)), threads);
        br.load(&mut late_save).unwrap();
        assert_eq!(save_of(&mut br), flat_r_pre_save);
        br.step().unwrap();
        assert_eq!(br.digest(), flat_r_digest);
        assert_eq!(save_of(&mut br), flat_r_save);
        let brev_log = brev.0.lock().unwrap().clone();
        assert_eq!(brev_log.len(), flat_r_events.len());
        assert!(brev_log.iter().all(|&(t, _)| t == clamped_at));

        let (mut bn, bnev) = watched(Some((RegionGrid::new(0), min_due)), threads);
        fill_mills(&mut bn);
        assert_eq!(save_of(&mut bn), base_save);
        for _ in 0..4 {
            bn.advance(250).unwrap();
        }
        assert_eq!(bn.digest(), base_digest);
        assert_eq!(*bnev.0.lock().unwrap(), base_events);
        assert_eq!(save_of(&mut bn), after_save);
    }
}

#[test]
fn shared_world_workers_match_the_flat_world_every_millisecond() {
    use mw_runtime::profile::WorldProfile;
    use mw_runtime::{ThreadMode, WorldWorkers};

    fn world(workers: &WorldWorkers) -> World {
        let mut set = ModuleSet::new();
        set.add(MillMod(Some((RegionGrid::default(), 1))));
        if let Some(pool) = workers.pool() {
            set.sim_pool(pool.clone());
        }
        set.build(WorldConfig {
            tick_ms: 50,
            threads: workers.budget().sim,
            seed: 7,
        })
        .unwrap()
    }

    fn place(w: &mut World) {
        fill_mills(w);
        // 非整步唤醒、同毫秒多个区域到期，分区跨负坐标和高低层。
        for (op, x) in (201..).zip([-129, -65, -1, 64, 129]) {
            w.submit(RawCmd {
                player: 1,
                op,
                expected_revision: w.revision("base:mill").unwrap(),
                target: "base:mill".into(),
                payload: format!("place {x} {} 77 7", 3 * x).into_bytes(),
            })
            .unwrap();
        }
    }

    let mut baseline = ModuleSet::new();
    baseline.add(MillMod(None));
    let mut serial = baseline
        .build(WorldConfig {
            seed: 7,
            ..Default::default()
        })
        .unwrap();
    place(&mut serial);
    let trace: Vec<_> = (1..=400)
        .map(|_| {
            serial.advance(1).unwrap();
            (serial.digest(), serial.dropped_events())
        })
        .collect();
    for sim in [1, 2, 4, 8] {
        let request = ThreadMode::Manual { sim, chunks: 3 }.resolve(12);
        let workers = WorldWorkers::new(&WorldProfile::test(), request).unwrap();
        let mut w = world(&workers);
        place(&mut w);
        for (i, expected) in trace.iter().enumerate() {
            w.advance(1).unwrap();
            let observed = (w.digest(), w.dropped_events());
            assert_eq!(&observed, expected, "threads={sim} ms={}", i + 1);
        }
        let mut jump = world(&workers);
        place(&mut jump);
        jump.advance(400).unwrap();
        assert_eq!(jump.digest(), serial.digest());
        assert_eq!(save_of(&mut jump), save_of(&mut serial));
    }
}
