//! 储能、抽水蓄能与输电接线模块（mw-mod-gridstore）契约测试。

use mw_mod_gridstore::{
    GridStoreDispatched, GridStoreModule, GridStoreSnapshot, GridStoreSystem, GRIDSTORE_ID,
};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 43,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, expected_revision: u64, text: &str) -> RawCmd {
    RawCmd {
        target: GRIDSTORE_ID.into(),
        player: 1,
        op,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    }
}

#[derive(Clone, Default)]
struct DispatchObs(Arc<Mutex<Vec<GridStoreDispatched>>>);

impl System for DispatchObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:gridstore_obs"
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
        for (_, ev) in ctx.events::<GridStoreDispatched>() {
            g.push(*ev);
            any = true;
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

struct ObsMod(DispatchObs);

impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:gridstore_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

fn snap(w: &World) -> &GridStoreSnapshot {
    w.snapshot::<GridStoreSnapshot>().unwrap().1
}

#[test]
fn cabinet_pumped_lines_meter_events_and_idle() {
    let obs = DispatchObs::default();
    let mut set = ModuleSet::new();
    set.add(GridStoreModule).add(ObsMod(obs.clone()));
    let mut w = set.build(cfg(1)).unwrap();

    let r1 = w.submit(cmd(1, 0, "cabinet_add 1 1")).unwrap().revision;
    let r2 = w
        .submit(cmd(2, r1, "cabinet_mode 1 100 0"))
        .unwrap()
        .revision;
    let r3 = w
        .submit(cmd(3, r2, "pumped_add 10 1000 10 bookkeep"))
        .unwrap()
        .revision;
    let r4 = w
        .submit(cmd(4, r3, "pumped_mode 10 90 0"))
        .unwrap()
        .revision;
    let line = w.submit(cmd(5, r4, "line_add 1 2 2 1")).unwrap();
    assert_eq!(u64::from_le_bytes(line.output.try_into().unwrap()), 480);

    // Tier-1 储能柜端口上限 30，1000 ms 内仅充入 30_000 mu；抽水蓄能充入能量亦低于输入。
    w.advance(1_000).unwrap();
    assert_eq!(w.dropped_events(), 0);
    let mid = snap(&w);
    assert_eq!(mid.cabinets[0].port_cap, 30);
    assert_eq!(mid.cabinets[0].stored_mu, 30_000);
    assert!(mid.stations[0].stored_mu > 0);
    assert_eq!(mid.line_capacity_sum, 480);
    assert!(mid.meter_last_power > 0);
    assert!(!obs.0.lock().unwrap().is_empty());

    // 调整水头至 20、切换为放电，再测试故障停机后不放电。
    let rev = w.snapshot::<GridStoreSnapshot>().unwrap().0;
    let r5 = w
        .submit(cmd(6, rev, "cabinet_mode 1 0 10"))
        .unwrap()
        .revision;
    let r6 = w.submit(cmd(7, r5, "pumped_head 10 20")).unwrap().revision;
    let _ = w.submit(cmd(8, r6, "pumped_mode 10 0 90")).unwrap();
    w.advance(500).unwrap();
    let after_dis = snap(&w);
    assert_eq!(after_dis.cabinets[0].stored_mu, 25_000);
    assert!(after_dis.total_discharged_mu > 5_000);

    let rev = w.snapshot::<GridStoreSnapshot>().unwrap().0;
    let discharged_before_break = after_dis.total_discharged_mu;
    let r7 = w
        .submit(cmd(9, rev, "pumped_broken 10 1"))
        .unwrap()
        .revision;
    let _ = w.submit(cmd(10, r7, "cabinet_mode 1 0 0")).unwrap();
    w.advance(300).unwrap();
    assert_eq!(snap(&w).total_discharged_mu, discharged_before_break);

    // 所有流控速率归零且无故障变更后系统应进入空闲。
    let mut plain = ModuleSet::new();
    plain.add(GridStoreModule);
    let mut idle_w = plain.build(cfg(1)).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 0);
    let _ = idle_w.submit(cmd(1, 0, "cabinet_add 1 1")).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 1);
    assert_eq!(idle_w.step().unwrap().systems_run, 0);
}

fn drive(threads: usize, segmented: bool) -> (u64, GridStoreSnapshot) {
    let mut set = ModuleSet::new();
    set.add(GridStoreModule);
    let mut w = set.build(cfg(threads)).unwrap();
    let r1 = w.submit(cmd(1, 0, "cabinet_add 1 2")).unwrap().revision;
    let r2 = w
        .submit(cmd(2, r1, "cabinet_mode 1 80 0"))
        .unwrap()
        .revision;
    let r3 = w
        .submit(cmd(3, r2, "pumped_add 2 500 8 recompute"))
        .unwrap()
        .revision;
    let r4 = w.submit(cmd(4, r3, "pumped_mode 2 60 0")).unwrap().revision;
    let _ = w.submit(cmd(5, r4, "line_add 1 3 4 3")).unwrap();
    if segmented {
        for _ in 0..20 {
            w.step().unwrap();
        }
    } else {
        w.advance(1_000).unwrap();
    }
    (w.digest(), snap(&w).clone())
}

#[test]
fn determinism_idempotency_and_validation() {
    let (d1, s1) = drive(1, false);
    for th in [2, 4, 8] {
        assert_eq!(drive(th, true), (d1, s1.clone()));
        assert_eq!(drive(th, false), (d1, s1.clone()));
    }

    let mut set = ModuleSet::new();
    set.add(GridStoreModule);
    let mut w = set.build(cfg(1)).unwrap();
    let first = w.submit(cmd(1, 0, "cabinet_add 1 1")).unwrap();
    let replay = w.submit(cmd(1, 0, "cabinet_add 1 1")).unwrap();
    assert_eq!(first, replay);
    assert!(w.submit(cmd(1, 0, "cabinet_add 1 2")).is_err());

    let rev = first.revision;
    assert!(w.submit(cmd(2, rev, "")).is_err());
    assert!(w.submit(cmd(3, rev, "unknown 1")).is_err());
    assert!(w.submit(cmd(4, rev, "cabinet_add 2 9")).is_err());
    assert!(w.submit(cmd(5, rev, "line_add 1 1 2 3")).is_err());
    assert!(w.submit(cmd(6, rev, "line_add 2 1 3 1")).is_err());
    assert!(w.submit(cmd(7, rev, "pumped_broken 99 0")).is_err());
}

#[test]
fn save_restore_and_disable_module() {
    let mut sys = GridStoreSystem::empty();
    sys.command(0, b"cabinet_add 1 2").unwrap();
    sys.command(0, b"cabinet_mode 1 60 0").unwrap();
    sys.command(0, b"pumped_add 2 500 12 bookkeep").unwrap();
    sys.command(0, b"pumped_mode 2 50 0").unwrap();
    sys.command(0, b"line_add 1 2 2 2").unwrap();
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[0xDE, 0xAD]).is_err());

    let mut trimmed = ModuleSet::new();
    trimmed
        .add(GridStoreModule)
        .add(ObsMod(DispatchObs::default()))
        .disable(GRIDSTORE_ID);
    let mut dw = trimmed.build(cfg(1)).unwrap();
    dw.advance(200).unwrap();
    assert!(dw.snapshot::<GridStoreSnapshot>().is_none());
    assert_eq!(*dw.snapshot::<usize>().unwrap().1, 0);
}
