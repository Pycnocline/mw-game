//! 调度批次划分、写冲突检测、环检测与乱序装配性质测试（验收 1）。

use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, Stage, System, Wake, WorldConfig,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

#[derive(Clone)]
struct ResSys {
    name: &'static str,
    stage: Stage,
    reads: &'static [&'static str],
    writes: &'static [&'static str],
    after: &'static [&'static str],
    counter: Option<Arc<AtomicU64>>,
    seen_rev: Option<Arc<AtomicU64>>,
    read_target: Option<&'static str>,
}

impl System for ResSys {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.name
    }
    fn stage(&self) -> Stage {
        self.stage
    }
    fn reads(&self) -> &[&'static str] {
        self.reads
    }
    fn writes(&self) -> &[&'static str] {
        self.writes
    }
    fn after(&self) -> &[&'static str] {
        self.after
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        if let Some(c) = &self.counter {
            c.fetch_add(1, Ordering::Relaxed);
        }
        if let (Some(target), Some(out)) = (self.read_target, &self.seen_rev) {
            if let Some((rev, _)) = ctx.read::<u64>(target) {
                out.store(rev, Ordering::Relaxed);
            }
        }
        ctx.changed();
        Wake::EveryTick
    }
    fn snapshot(&self) -> u64 {
        1
    }
    fn save(&self) -> Vec<u8> {
        Vec::new()
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(self.clone())
    }
}

struct FnMod(&'static str, Vec<ResSys>);
impl Module for FnMod {
    fn id(&self) -> &'static str {
        self.0
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        for s in &self.1 {
            b.system(s.clone())?;
        }
        Ok(())
    }
}

#[test]
fn parallel_batches_conflict_and_cycle() {
    let seen_a_from_c = Arc::new(AtomicU64::new(0));
    let mk = |name: &'static str,
              reads: &'static [&'static str],
              writes: &'static [&'static str],
              after: &'static [&'static str],
              read_target: Option<&'static str>,
              seen: Option<Arc<AtomicU64>>| ResSys {
        name,
        stage: Stage::Sim,
        reads,
        writes,
        after,
        counter: None,
        seen_rev: seen,
        read_target,
    };

    // A 写 R1，B 写 R2，C 读 R1 写 R3 -> 划分为 [[A, B], [C]]
    let mut set = ModuleSet::new();
    set.add(FnMod(
        "base:abc",
        vec![
            mk("base:a", &[], &["r1"], &[], None, None),
            mk("base:b", &[], &["r2"], &[], None, None),
            mk(
                "base:c",
                &["base:a", "r1"],
                &["r3"],
                &[],
                Some("base:a"),
                Some(seen_a_from_c.clone()),
            ),
        ],
    ));
    let mut world = set.build(WorldConfig::default()).unwrap();
    let rep = world.step().unwrap();
    assert_eq!(rep.batches, 2);
    assert_eq!(rep.systems_run, 3);
    assert_eq!(seen_a_from_c.load(Ordering::Relaxed), 1);

    // 再加 D 写 R1 且无显式先后 -> Conflict
    let mut conflict = ModuleSet::new();
    conflict.add(FnMod(
        "base:abcd",
        vec![
            mk("base:a", &[], &["r1"], &[], None, None),
            mk("base:b", &[], &["r2"], &[], None, None),
            mk("base:c", &["r1"], &["r3"], &[], None, None),
            mk("base:d", &[], &["r1"], &[], None, None),
        ],
    ));
    assert!(matches!(
        conflict.build(WorldConfig::default()),
        Err(BuildError::Conflict { .. })
    ));

    // 加 after 成环 -> Cycle
    let mut cycle = ModuleSet::new();
    cycle.add(FnMod(
        "base:cyc",
        vec![
            mk("base:a", &[], &["r1"], &["base:b"], None, None),
            mk("base:b", &[], &["r2"], &["base:a"], None, None),
        ],
    ));
    assert!(matches!(
        cycle.build(WorldConfig::default()),
        Err(BuildError::Cycle(_))
    ));
}

#[test]
fn random_50_schedules_are_order_independent() {
    const NAMES: [&str; 6] = [
        "base:s0", "base:s1", "base:s2", "base:s3", "base:s4", "base:s5",
    ];
    const AFTER: [&[&str]; 6] = [
        &["base:s0"],
        &["base:s1"],
        &["base:s2"],
        &["base:s3"],
        &["base:s4"],
        &["base:s5"],
    ];
    const RES: [&[&str]; 4] = [&["r0"], &["r1"], &["r2"], &["r3"]];
    let mut rng = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };

    for _ in 0..50 {
        let count = 3 + (next() as usize % 4);
        let mut specs = Vec::new();
        for i in 0..count {
            let r = RES[next() as usize % RES.len()];
            let w = RES[next() as usize % RES.len()];
            let after: &'static [&'static str] = if i > 0 && next() % 2 == 0 {
                AFTER[i - 1]
            } else {
                &[]
            };
            specs.push(ResSys {
                name: NAMES[i],
                stage: Stage::Sim,
                reads: r,
                writes: w,
                after,
                counter: None,
                seen_rev: None,
                read_target: None,
            });
        }
        let mut rev = specs.clone();
        rev.reverse();

        let mut m1 = ModuleSet::new();
        m1.add(FnMod("base:g1", specs));
        let mut m2 = ModuleSet::new();
        m2.add(FnMod("base:g2", rev));

        match (
            m1.build(WorldConfig {
                tick_ms: 50,
                threads: 1,
                seed: 1,
            }),
            m2.build(WorldConfig {
                tick_ms: 50,
                threads: 4,
                seed: 1,
            }),
        ) {
            (Ok(mut w1), Ok(mut w2)) => {
                let r1 = w1.step().unwrap();
                let r2 = w2.step().unwrap();
                assert_eq!(r1.batches, r2.batches);
                assert_eq!(w1.digest(), w2.digest());
            }
            (Err(e1), Err(e2)) => assert_eq!(format!("{e1:?}"), format!("{e2:?}")),
            (a, b) => panic!("装配结果不一致: {:?} vs {:?}", a.err(), b.err()),
        }
    }
}
