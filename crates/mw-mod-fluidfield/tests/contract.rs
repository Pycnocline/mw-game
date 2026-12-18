//! 地下流体田接线模块（mw-mod-fluidfield）契约测试。

use mw_mod_fluidfield::{
    FluidDrawn, FluidFieldModule, FluidFieldSnapshot, FluidFieldSystem, FLUIDFIELD_ID, RECOVER_MS,
};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, WorldConfig,
};
use std::sync::{Arc, Mutex};

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 29,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, rev: u64, payload: &str) -> RawCmd {
    RawCmd {
        target: FLUIDFIELD_ID.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: payload.as_bytes().to_vec(),
    }
}

#[derive(Clone, Default)]
struct DrawnObs(Arc<Mutex<Vec<FluidDrawn>>>);
impl System for DrawnObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:drawnobs"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut g = self.0.lock().unwrap();
        let mut any = false;
        for (_, ev) in ctx.events::<FluidDrawn>() {
            if !g.contains(ev) {
                g.push(*ev);
                any = true;
            }
        }
        drop(g);
        if any {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}
struct ObsMod(DrawnObs);
impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:drawnobs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

#[test]
fn drawdown_decay_recovery_events_and_idempotency() {
    let obs = DrawnObs::default();
    let mut set = ModuleSet::new();
    set.add(FluidFieldModule).add(ObsMod(obs.clone()));
    let mut w = set.build(cfg(1)).unwrap();

    assert!(w
        .submit(cmd(1, 0, "field_add 0 0 crude_oil 100 120"))
        .is_err());
    let mut r = w
        .submit(cmd(2, 0, "field_add 1 -2 crude_oil 1000 500"))
        .unwrap()
        .revision;

    let first = w.submit(cmd(3, r, "draw 1 -2")).unwrap();
    assert_eq!(first, w.submit(cmd(3, r, "draw 1 -2")).unwrap());
    w.advance(100).unwrap();
    assert_eq!(w.dropped_events(), 0);
    assert_eq!(obs.0.lock().unwrap().len(), 1);

    // 连续开采直到触发 20% 维持产量平台，此时不再跌破平台且储量停止扣减。
    r = w.snapshot::<FluidFieldSnapshot>().unwrap().0;
    for op in 4..20 {
        let rc = w.submit(cmd(op, r, "draw 1 -2")).unwrap();
        r = rc.revision;
    }
    let (_, after_draw) = w.snapshot::<FluidFieldSnapshot>().unwrap();
    let f = &after_draw.fields[0];
    assert!(f.sustained && f.next_out == 100);
    let low_reserve = f.reserve;

    // 停抽经过 2 个 RECOVER_MS，储量按规则每 600 秒恢复 1% 初始储量（+20 ml）。
    w.advance(RECOVER_MS * 2).unwrap();
    let (_, recovered) = w.snapshot::<FluidFieldSnapshot>().unwrap();
    assert_eq!(recovered.fields[0].reserve, low_reserve + 20);
}

#[test]
fn determinism_save_restore_and_disable() {
    let run = |threads: usize, segmented: bool| {
        let mut set = ModuleSet::new();
        set.add(FluidFieldModule);
        let mut w = set.build(cfg(threads)).unwrap();
        let mut r = w
            .submit(cmd(1, 0, "field_add 0 0 crude_oil 1000 500"))
            .unwrap()
            .revision;
        r = w.submit(cmd(2, r, "draw 0 0")).unwrap().revision;
        let _ = w.submit(cmd(3, r, "draw 0 0")).unwrap();
        if segmented {
            for _ in 0..20 {
                w.step().unwrap();
            }
        } else {
            w.advance(1_000).unwrap();
        }
        (
            w.digest(),
            w.snapshot::<FluidFieldSnapshot>().unwrap().1.clone(),
        )
    };
    let (d1, s1) = run(1, false);
    for th in [2, 4, 8] {
        let (dt, st) = run(th, true);
        assert_eq!((dt, st), (d1, s1.clone()));
    }

    let mut sys = FluidFieldSystem::empty();
    sys.command(0, b"field_add 3 4 light_gas 2000 400").unwrap();
    sys.command(0, b"draw 3 4").unwrap();
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[1, 2]).is_err());

    let mut trimmed = ModuleSet::new();
    trimmed
        .add(FluidFieldModule)
        .add(ObsMod(DrawnObs::default()))
        .disable(FLUIDFIELD_ID);
    let mut dw = trimmed.build(cfg(1)).unwrap();
    dw.advance(200).unwrap();
    assert!(dw.snapshot::<FluidFieldSnapshot>().is_none());
    assert_eq!(*dw.snapshot::<usize>().unwrap().1, 0);
}
