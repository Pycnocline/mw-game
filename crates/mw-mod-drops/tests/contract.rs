//! 世界掉落物接线模块（mw-mod-drops）契约测试。

use mw_mod_drops::{DropCollected, DropsModule, DropsSnapshot, DropsSystem, DROPS_ID};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 31,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, expected_revision: u64, text: &str) -> RawCmd {
    RawCmd {
        target: DROPS_ID.into(),
        player: 1,
        op,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    }
}

#[derive(Clone, Default)]
struct CollectObs(Arc<Mutex<Vec<DropCollected>>>);

impl System for CollectObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:drop_obs"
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
        for (_, ev) in ctx.events::<DropCollected>() {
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

struct ObsMod(CollectObs);

impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:drop_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

fn drops_snap(w: &World) -> &DropsSnapshot {
    w.snapshot::<DropsSnapshot>().unwrap().1
}

#[test]
fn spawn_fall_merge_collect_and_idle() {
    let obs = CollectObs::default();
    let mut set = ModuleSet::new();
    set.add(DropsModule).add(ObsMod(obs.clone()));
    let mut w = set.build(cfg(1)).unwrap();
    assert!(drops_snap(&w).drops.is_empty());

    let r1 = w
        .submit(cmd(1, 0, "spawn 2000 3000 2000 0 0 0 7 10 200"))
        .unwrap();
    let id1 = u64::from_le_bytes(r1.output.try_into().unwrap());
    let r2 = w
        .submit(cmd(2, r1.revision, "spawn 2100 3000 2000 0 0 0 7 15 200"))
        .unwrap();
    let id2 = u64::from_le_bytes(r2.output.try_into().unwrap());
    assert_ne!(id1, id2);

    w.advance(2_000).unwrap();
    let settled = drops_snap(&w);
    assert_eq!(settled.total_spawned, 25);
    assert_eq!(settled.drop_count, 1);
    assert_eq!(settled.drops[0].item, 7);
    assert_eq!(settled.drops[0].count, 25);
    assert!((settled.drops[0].pos[1] - 1.0).abs() < 0.25);

    let rev = w.snapshot::<DropsSnapshot>().unwrap().0;
    let c1 = w.submit(cmd(3, rev, "collect 2000 1000 2000 12")).unwrap();
    assert_eq!(u32::from_le_bytes(c1.output.try_into().unwrap()), 12);
    w.step().unwrap();
    let mid = drops_snap(&w);
    assert_eq!(mid.total_picked, 12);
    assert_eq!(mid.drop_count, 1);
    assert_eq!(mid.drops[0].count, 13);

    let rev = w.snapshot::<DropsSnapshot>().unwrap().0;
    let c2 = w.submit(cmd(4, rev, "collect 2000 1000 2000 30")).unwrap();
    assert_eq!(u32::from_le_bytes(c2.output.try_into().unwrap()), 13);
    w.step().unwrap();
    let done = drops_snap(&w);
    assert_eq!(done.total_picked, 25);
    assert_eq!(done.drop_count, 0);
    assert!(done.drops.is_empty());
    assert_eq!(w.dropped_events(), 0);
    assert_eq!(
        *obs.0.lock().unwrap(),
        vec![
            DropCollected { item: 7, count: 12 },
            DropCollected { item: 7, count: 13 },
        ]
    );

    let mut plain = ModuleSet::new();
    plain.add(DropsModule);
    let mut idle_w = plain.build(cfg(1)).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 0);
}

#[test]
fn scatter_splits_into_stacks() {
    let mut set = ModuleSet::new();
    set.add(DropsModule);
    let mut w = set.build(cfg(1)).unwrap();
    let rc = w
        .submit(cmd(1, 0, "scatter 4000 2500 4000 9 130 100"))
        .unwrap();
    assert_eq!(u32::from_le_bytes(rc.output.try_into().unwrap()), 130);
    w.step().unwrap();
    let snap = drops_snap(&w);
    assert_eq!(snap.drop_count, 3);
    assert_eq!(snap.drops.iter().map(|d| d.count).sum::<u32>(), 130);
    assert_eq!(snap.total_spawned, 130);
}

fn drive_script(threads: usize, segmented: bool) -> (u64, DropsSnapshot) {
    let mut set = ModuleSet::new();
    set.add(DropsModule);
    let mut w = set.build(cfg(threads)).unwrap();
    let r1 = w
        .submit(cmd(1, 0, "spawn 1000 4000 1000 500 2000 0 11 10 150"))
        .unwrap()
        .revision;
    let _ = w
        .submit(cmd(2, r1, "scatter 1200 4000 1000 11 70 150"))
        .unwrap();
    if segmented {
        for _ in 0..30 {
            w.step().unwrap();
        }
    } else {
        w.advance(1_500).unwrap();
    }
    let rev = w.snapshot::<DropsSnapshot>().unwrap().0;
    let _ = w.submit(cmd(3, rev, "collect 1200 1000 1000 32")).unwrap();
    w.step().unwrap();
    (w.digest(), drops_snap(&w).clone())
}

#[test]
fn determinism_across_threads_and_step_modes() {
    let (base_digest, base_snap) = drive_script(1, true);
    assert_eq!(drive_script(1, false), (base_digest, base_snap.clone()));
    for threads in [2, 4, 8] {
        assert_eq!(
            drive_script(threads, true),
            (base_digest, base_snap.clone())
        );
        assert_eq!(
            drive_script(threads, false),
            (base_digest, base_snap.clone())
        );
    }
}

#[test]
fn command_idempotency_and_validation() {
    let mut set = ModuleSet::new();
    set.add(DropsModule);
    let mut w = set.build(cfg(1)).unwrap();

    let first = w.submit(cmd(10, 0, "spawn 0 3000 0 0 0 0 5 4 0")).unwrap();
    let replay = w.submit(cmd(10, 0, "spawn 0 3000 0 0 0 0 5 4 0")).unwrap();
    assert_eq!(first, replay);
    assert!(w.submit(cmd(10, 0, "spawn 0 3000 0 0 0 0 5 8 0")).is_err());

    let rev = first.revision;
    assert!(w.submit(cmd(11, rev, "")).is_err());
    assert!(w.submit(cmd(12, rev, "unknown 1")).is_err());
    assert!(w
        .submit(cmd(13, rev, "spawn 0 3000 0 0 0 0 5 0 0"))
        .is_err());
    assert!(w.submit(cmd(14, rev, "scatter 0 3000 0 5 0 0")).is_err());
    assert!(w.submit(cmd(15, rev, "collect 0 1000 0 0")).is_err());
    assert!(w.submit(cmd(16, rev, "collect 0 1000 0 10 extra")).is_err());
}

#[test]
fn save_restore_and_disable_module() {
    let mut sys = DropsSystem::empty();
    sys.command(0, b"spawn 3000 4000 3000 200 1000 0 3 20 100")
        .unwrap();
    sys.command(0, b"collect 3000 1000 3000 5").unwrap();
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[0xFF, 0x00, 0x01]).is_err());

    let mut trimmed = ModuleSet::new();
    trimmed
        .add(DropsModule)
        .add(ObsMod(CollectObs::default()))
        .disable(DROPS_ID);
    let mut dw = trimmed.build(cfg(1)).unwrap();
    dw.advance(200).unwrap();
    assert!(dw.snapshot::<DropsSnapshot>().is_none());
    assert_eq!(*dw.snapshot::<usize>().unwrap().1, 0);
}
