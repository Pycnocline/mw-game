//! 结算系统确定性调度、命令幂等、持久化与模块停用测试。

use mw_mod_settle::{BaseDue, SettleModule, SettleSnapshot, SettleSystem, SETTLE_ID};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, WorldConfig,
};
use mw_settle::Policy;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct DueObs(Arc<Mutex<Vec<BaseDue>>>);
impl System for DueObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:dueobs"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut guard = self.0.lock().unwrap();
        let mut any = false;
        for (_, ev) in ctx.events::<BaseDue>() {
            if !guard.contains(ev) {
                guard.push(*ev);
                any = true;
            }
        }
        drop(guard);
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

struct ObsMod(DueObs);
impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:dueobs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

struct IdlePeer;
impl System for IdlePeer {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        "base:peer"
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        ctx.changed();
        Wake::At(ctx.now_ms() + 100)
    }
    fn snapshot(&self) -> u64 {
        1
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self)
    }
}
impl Module for IdlePeer {
    fn id(&self) -> &'static str {
        "base:peer"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Self)
    }
}

fn cmd(op: u64, rev: u64, payload: &str) -> RawCmd {
    RawCmd {
        target: SETTLE_ID.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: payload.as_bytes().to_vec(),
    }
}

#[test]
fn settle_system_determinism_persistence_and_disable() {
    let run = |threads: usize, segmented: bool| {
        let obs = DueObs::default();
        let mut set = ModuleSet::new();
        set.add(SettleModule::default()).add(ObsMod(obs.clone()));
        let mut w = set
            .build(WorldConfig {
                seed: 9,
                tick_ms: 50,
                threads,
            })
            .unwrap();
        let r = w.submit(cmd(1, 0, "touch 1")).unwrap().revision;
        let c1 = w.submit(cmd(2, r, "schedule 1 200")).unwrap();
        assert_eq!(c1, w.submit(cmd(2, r, "schedule 1 200")).unwrap());
        let r = c1.revision;
        let r = w.submit(cmd(3, r, "record 1 200 4 1 0")).unwrap().revision;
        w.submit(cmd(4, r, "note 1 order_done 7 25")).unwrap();
        assert!(w.submit(cmd(5, r + 1, "schedule 1 0")).is_err());
        if segmented {
            for _ in 0..8 {
                w.step().unwrap();
            }
        } else {
            w.advance(400).unwrap();
        }
        assert_eq!(w.dropped_events(), 0);
        assert_eq!(
            *obs.0.lock().unwrap(),
            vec![BaseDue {
                base: 1,
                at_ms: 200
            }]
        );
        (
            w.digest(),
            w.snapshot::<SettleSnapshot>().unwrap().1.clone(),
        )
    };
    let (d1, s1) = run(1, false);
    for th in [2, 4, 8] {
        let (dt, st) = run(th, true);
        assert_eq!((dt, st), (d1, s1.clone()));
    }
    assert_eq!((s1.due_dispatched, s1.note_count), (1, 1));

    let mut sys = SettleSystem::with_policy(Policy::default());
    sys.command(0, b"touch 2").unwrap();
    sys.command(0, b"schedule 2 500").unwrap();
    sys.command(0, b"note 2 starved 9 3").unwrap();
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[1, 2]).is_err());

    let mut trimmed = ModuleSet::new();
    trimmed
        .add(SettleModule::default())
        .add(IdlePeer)
        .disable(SETTLE_ID);
    let mut dw = trimmed.build(WorldConfig::default()).unwrap();
    dw.advance(200).unwrap();
    assert!(dw.snapshot::<SettleSnapshot>().is_none());
}

/// 已有较晚的预约时，后来登记的较早预约也要准时到期。
#[test]
fn an_earlier_booking_moves_the_wake_forward() {
    let obs = DueObs::default();
    let mut set = ModuleSet::new();
    set.add(SettleModule::default()).add(ObsMod(obs.clone()));
    let mut w = set.build(WorldConfig::default()).unwrap();
    let r = w.submit(cmd(1, 0, "schedule 1 10000")).unwrap().revision;
    w.advance(100).unwrap();
    let r = w.revision(SETTLE_ID).unwrap().max(r);
    w.submit(cmd(2, r, "schedule 2 500")).unwrap();
    w.advance(900).unwrap();
    let early = BaseDue {
        base: 2,
        at_ms: 500,
    };
    assert_eq!(*obs.0.lock().unwrap(), [early]);
    let (_, view) = w.snapshot::<SettleSnapshot>().unwrap();
    assert_eq!((view.pending_wakeups, view.due_dispatched), (1, 1));
    w.advance(9_000).unwrap();
    assert_eq!(obs.0.lock().unwrap().len(), 2);
}
