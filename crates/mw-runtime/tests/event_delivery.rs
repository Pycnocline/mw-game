//! 精确唤醒下同刻广播、未读保留与跨步清理。读取日志不做业务侧去重。
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, Stage, System, Wake, World, WorldConfig,
};

#[derive(Clone)]
struct Source;
impl System for Source {
    type Snapshot = ();
    fn name(&self) -> &'static str {
        "base:producer"
    }
    fn stage(&self) -> Stage {
        Stage::PreSim
    }
    fn first_wake(&self) -> Wake {
        Wake::At(1)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        ctx.emit(1u32);
        ctx.emit(7u16);
        ctx.emit(8u16);
        ctx.emit(9u16);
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

#[derive(Clone)]
struct Reader {
    name: &'static str,
    stage: Stage,
    at: u64,
    relay: bool,
    seen: Vec<(u64, u32)>,
}
impl System for Reader {
    type Snapshot = Vec<(u64, u32)>;
    fn name(&self) -> &'static str {
        self.name
    }
    fn stage(&self) -> Stage {
        self.stage
    }
    fn first_wake(&self) -> Wake {
        Wake::At(self.at)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        if self.at == 1 {
            self.seen
                .extend(ctx.events::<u32>().map(|(_, v)| (now, *v)));
        } else {
            self.seen
                .extend(ctx.events::<u16>().map(|(_, v)| (now, u32::from(*v))));
        }
        if self.relay && now == 1 {
            ctx.emit(true);
        }
        ctx.changed();
        Wake::EveryTick
    }
    fn snapshot(&self) -> Self::Snapshot {
        self.seen.clone()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(self.clone())
    }
}

struct Messages {
    relay: bool,
    late: u64,
}
impl Module for Messages {
    fn id(&self) -> &'static str {
        "base:messages"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Source)?;
        for (name, stage, at, relay) in [
            ("base:first", Stage::Sim, 1, self.relay),
            ("base:peer", Stage::Sim, 1, false),
            ("base:last", Stage::Snapshot, 1, false),
            ("base:late", Stage::PostSim, self.late, false),
        ] {
            b.system(Reader {
                name,
                stage,
                at,
                relay,
                seen: vec![],
            })?;
        }
        Ok(())
    }
}

fn world(threads: usize, relay: bool, late: u64) -> World {
    ModuleSet::new()
        .add(Messages { relay, late })
        .build(WorldConfig {
            threads,
            tick_ms: 50,
            ..WorldConfig::default()
        })
        .unwrap()
}
fn log<'a>(w: &'a World, name: &str) -> &'a [(u64, u32)] {
    w.snapshot_of::<Vec<(u64, u32)>>(name).unwrap().1
}

#[test]
fn one_broadcast_even_without_new_events_and_no_other_stage_steals_it() {
    for threads in [1, 4] {
        for relay in [false, true] {
            let mut w = world(threads, relay, 50);
            w.advance(100).unwrap();
            for name in ["base:first", "base:peer", "base:last"] {
                assert_eq!(log(&w, name), [(1, 1)]);
            }
            assert_eq!(log(&w, "base:late"), [(50, 7), (50, 8), (50, 9)]);
            // 仅有可选的布尔通知无人读取。
            assert_eq!(w.dropped_events(), u64::from(relay));
        }
    }
}

#[test]
fn unread_retained_for_one_step_and_no_delivery_after_deadline() {
    for late in [51, 52, 100] {
        let mut whole = world(1, false, late);
        whole.advance(100).unwrap();
        let mut split = world(4, false, late);
        split.advance(50).unwrap();
        assert_eq!(split.dropped_events(), 0);
        split.advance(1).unwrap();
        split.advance(49).unwrap();
        for w in [&whole, &split] {
            if late == 51 {
                assert_eq!(log(w, "base:late"), [(51, 7), (51, 8), (51, 9)]);
                assert_eq!(w.dropped_events(), 0);
            } else {
                assert!(log(w, "base:late").is_empty());
                assert_eq!(w.dropped_events(), 3);
            }
        }
    }
}
