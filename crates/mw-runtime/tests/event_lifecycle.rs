//! 事件生命周期：后阶段读者不饿死前阶段订阅者、世界事件统一发布、存档安全边界。
use mw_runtime::{
    BlockPlaced, BlockPos, BuildError, Builder, Context, MemoryStore, Module, ModuleSet, SaveError,
    Stage, System, Wake, World, WorldConfig,
};

#[derive(Clone)]
struct Emit;
impl System for Emit {
    type Snapshot = ();
    fn name(&self) -> &'static str {
        "base:emit"
    }
    fn stage(&self) -> Stage {
        Stage::Sim
    }
    fn first_wake(&self) -> Wake {
        Wake::At(50)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        ctx.emit(5u32);
        Wake::Idle
    }
    fn snapshot(&self) {}
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(self.clone())
    }
}

/// 每刻读取 u32 与 BlockPlaced，记录 (时刻, 值)。
#[derive(Clone)]
struct Reader(&'static str, Stage, Vec<(u64, u64)>);
impl System for Reader {
    type Snapshot = Vec<(u64, u64)>;
    fn name(&self) -> &'static str {
        self.0
    }
    fn stage(&self) -> Stage {
        self.1
    }
    fn first_wake(&self) -> Wake {
        Wake::At(50)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let mut got: Vec<_> = ctx
            .events::<u32>()
            .map(|(_, v)| (now, u64::from(*v)))
            .collect();
        got.extend(ctx.events::<BlockPlaced>().map(|(s, b)| {
            assert_eq!(s, "base:world");
            (now, u64::from(b.block) + 1000)
        }));
        if !got.is_empty() {
            self.2.extend(got);
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> Self::Snapshot {
        self.2.clone()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(self.clone())
    }
}

struct M;
impl Module for M {
    fn id(&self) -> &'static str {
        "base:evlife"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Emit)?;
        b.system(Reader("base:early", Stage::PreSim, vec![]))?;
        b.system(Reader("base:late", Stage::PostSim, vec![]))
    }
}

fn world() -> World {
    ModuleSet::new()
        .add(M)
        .build(WorldConfig {
            tick_ms: 50,
            threads: 2,
            seed: 0,
        })
        .unwrap()
}
fn log<'a>(w: &'a World, n: &str) -> &'a [(u64, u64)] {
    w.snapshot_of::<Vec<(u64, u64)>>(n).unwrap().1
}

#[test]
fn late_stage_reader_does_not_starve_early_stage_subscriber() {
    for split in [false, true] {
        let mut w = world();
        if split {
            for _ in 0..4 {
                w.advance(25).unwrap();
            }
        } else {
            w.advance(100).unwrap();
        }
        // 后阶段同刻读到；前阶段订阅者在下一步读到，且各只读一次。
        assert_eq!(log(&w, "base:late"), [(50, 5)]);
        assert_eq!(log(&w, "base:early"), [(100, 5)]);
        assert_eq!(w.dropped_events(), 0);
    }
}

#[test]
fn published_world_events_reach_every_subscriber_once() {
    let mut w = world();
    w.advance(50).unwrap();
    w.publish(BlockPlaced {
        pos: BlockPos::new(1, 2, 3),
        block: 9,
    });
    w.advance(100).unwrap();
    for n in ["base:early", "base:late"] {
        let seen: Vec<_> = log(&w, n).iter().filter(|(_, v)| *v == 1009).collect();
        assert_eq!(seen.len(), 1, "{n}: {:?}", log(&w, n));
    }
}

#[test]
fn save_at_boundary_refuses_pending_events() {
    let mut w = world();
    w.advance(50).unwrap();
    let mut store = MemoryStore::default();
    assert!(matches!(
        w.save_at_boundary(&mut store),
        Err(SaveError::PendingEvents { count: 1 })
    ));
    assert_eq!(w.pending_events(), 1);
    w.advance(100).unwrap();
    assert_eq!(w.pending_events(), 0);
    w.save_at_boundary(&mut store).unwrap();
}

#[test]
fn events_nobody_reads_do_not_hold_up_a_save() {
    let mut w = world();
    w.advance(100).unwrap();
    let mut store = MemoryStore::default();
    // 头一次出现时还不知道有没有人读，要等。
    w.publish("unheard");
    assert!(w.save_at_boundary(&mut store).is_err());
    w.advance(200).unwrap();
    w.save_at_boundary(&mut store).unwrap();
    // 没人读过，以后不等；有人读的照样要等。
    w.publish("unheard");
    assert_eq!((w.pending_events(), w.awaited_events()), (1, 0));
    w.save_at_boundary(&mut store).unwrap();
    w.publish(BlockPlaced {
        pos: BlockPos::new(1, 2, 3),
        block: 9,
    });
    assert!(w.save_at_boundary(&mut store).is_err());
}
