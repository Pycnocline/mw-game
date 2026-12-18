//! 线程数无关性、分段推进一致、Wake::At 跳步与阶段事件确定排序（验收 2、3、5）。

use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, Stage, System, Wake, WorldConfig,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

struct CounterSys {
    name: &'static str,
    stage: Stage,
    count: u64,
    sum: u64,
    wakes: Vec<u64>,
    hits: Option<Arc<AtomicU64>>,
}

impl System for CounterSys {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.name
    }
    fn stage(&self) -> Stage {
        self.stage
    }
    fn first_wake(&self) -> Wake {
        self.wakes
            .first()
            .copied()
            .map_or(Wake::EveryTick, Wake::At)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        if let Some(h) = &self.hits {
            h.fetch_add(1, Ordering::Relaxed);
        }
        self.count += 1;
        self.sum = self.sum.wrapping_add(ctx.now_ms() ^ ctx.seed());
        ctx.changed();
        if self.wakes.is_empty() {
            Wake::EveryTick
        } else {
            self.wakes
                .get(self.count as usize)
                .copied()
                .map_or(Wake::Idle, Wake::At)
        }
    }
    fn snapshot(&self) -> u64 {
        self.sum
    }
    fn save(&self) -> Vec<u8> {
        [self.count.to_le_bytes(), self.sum.to_le_bytes()].concat()
    }
    fn restore(&self, _: u32, b: &[u8]) -> Result<Self, String> {
        let count = u64::from_le_bytes(b[0..8].try_into().map_err(|_| "bad")?);
        let sum = u64::from_le_bytes(b[8..16].try_into().map_err(|_| "bad")?);
        Ok(Self {
            name: self.name,
            stage: self.stage,
            count,
            sum,
            wakes: self.wakes.clone(),
            hits: self.hits.clone(),
        })
    }
}

struct MultiCounterMod;
impl Module for MultiCounterMod {
    fn id(&self) -> &'static str {
        "base:counters"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        for name in [
            "base:c0", "base:c1", "base:c2", "base:c3", "base:c4", "base:c5", "base:c6", "base:c7",
            "base:c8", "base:c9",
        ] {
            b.system(CounterSys {
                name,
                stage: Stage::Sim,
                count: 0,
                sum: 0,
                wakes: vec![],
                hits: None,
            })?;
        }
        Ok(())
    }
}

#[test]
fn thread_count_independence_and_segmented_advance() {
    let mut seqs = Vec::new();
    for threads in [1, 2, 4, 8] {
        let mut set = ModuleSet::new();
        set.add(MultiCounterMod);
        let mut w = set
            .build(WorldConfig {
                tick_ms: 50,
                threads,
                seed: 42,
            })
            .unwrap();
        let mut digests = Vec::new();
        for s in 1..=1200 {
            w.step().unwrap();
            if s % 100 == 0 {
                digests.push(w.digest());
            }
        }
        seqs.push(digests);
    }
    assert!(seqs.windows(2).all(|p| p[0] == p[1]));

    // 一次 advance(60_000) 与 step() 1200 次结果一致
    let mut set = ModuleSet::new();
    set.add(MultiCounterMod);
    let mut fast = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 4,
            seed: 42,
        })
        .unwrap();
    fast.advance(60_000).unwrap();
    assert_eq!(fast.now_ms(), 60_000);
    assert_eq!(fast.digest(), *seqs[0].last().unwrap());
}

#[test]
fn wake_at_skips_empty_steps() {
    let hits = Arc::new(AtomicU64::new(0));
    struct WakeMod(Arc<AtomicU64>);
    impl Module for WakeMod {
        fn id(&self) -> &'static str {
            "base:wake"
        }
        fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
            b.system(CounterSys {
                name: "base:wake_sys",
                stage: Stage::Sim,
                count: 0,
                sum: 0,
                wakes: vec![500, 1234],
                hits: Some(self.0.clone()),
            })
        }
    }

    let mut s1 = ModuleSet::new();
    s1.add(WakeMod(hits.clone()));
    let mut w_step = s1.build(WorldConfig::default()).unwrap();
    for _ in 0..40 {
        w_step.step().unwrap();
    }
    assert_eq!(hits.load(Ordering::Relaxed), 2);

    let hits2 = Arc::new(AtomicU64::new(0));
    let mut s2 = ModuleSet::new();
    s2.add(WakeMod(hits2.clone()));
    let mut w_adv = s2.build(WorldConfig::default()).unwrap();
    w_adv.advance(2_000).unwrap();
    assert_eq!(hits2.load(Ordering::Relaxed), 2);
    assert_eq!(w_step.digest(), w_adv.digest());
}

#[test]
fn parallel_event_ordering_and_dropped_count() {
    struct Emitter(&'static str, Vec<u32>);
    impl System for Emitter {
        type Snapshot = ();
        fn name(&self) -> &'static str {
            self.0
        }
        fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
            for &v in &self.1 {
                ctx.emit(v);
            }
            Wake::Idle
        }
        fn snapshot(&self) {}
        fn save(&self) -> Vec<u8> {
            vec![]
        }
        fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
            Ok(Self(self.0, self.1.clone()))
        }
    }
    struct ReaderSys(Arc<Mutex<Vec<u32>>>);
    impl System for ReaderSys {
        type Snapshot = ();
        fn name(&self) -> &'static str {
            "base:reader"
        }
        fn stage(&self) -> Stage {
            Stage::PostSim
        }
        fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
            let mut out = self.0.lock().unwrap();
            for (_, v) in ctx.events::<u32>() {
                out.push(*v);
            }
            Wake::Idle
        }
        fn snapshot(&self) {}
        fn save(&self) -> Vec<u8> {
            vec![]
        }
        fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
            Ok(Self(self.0.clone()))
        }
    }
    struct EvMod(Option<Arc<Mutex<Vec<u32>>>>);
    impl Module for EvMod {
        fn id(&self) -> &'static str {
            "base:ev"
        }
        fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
            // S1（序号靠后 "base:s_3"）先添加但排在 S2（"base:s_1"）之后
            b.system(Emitter("base:s_3", vec![1, 2]))?;
            b.system(Emitter("base:s_1", vec![3]))?;
            if let Some(log) = &self.0 {
                b.system(ReaderSys(log.clone()))?;
            }
            Ok(())
        }
    }

    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut set = ModuleSet::new();
    set.add(EvMod(Some(seen.clone())));
    let mut w = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 4,
            seed: 0,
        })
        .unwrap();
    w.step().unwrap();
    assert_eq!(*seen.lock().unwrap(), vec![3, 1, 2]);
    assert_eq!(w.dropped_events(), 0);

    // 无读者时，保留一步后在下一步丢弃并计 +3
    let mut no_reader = ModuleSet::new();
    no_reader.add(EvMod(None));
    let mut w2 = no_reader
        .build(WorldConfig {
            tick_ms: 50,
            threads: 4,
            seed: 0,
        })
        .unwrap();
    w2.step().unwrap();
    assert_eq!(w2.dropped_events(), 0);
    w2.step().unwrap();
    assert_eq!(w2.dropped_events(), 3);
}
