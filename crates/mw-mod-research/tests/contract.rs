//! 研究解锁与能级成长接线模块（mw-mod-research）契约测试。

use mw_mod_research::{
    Pause, ResearchModule, ResearchSnapshot, ResearchSystem, ResearchUnlocked, RESEARCH_ID,
};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};

const GRAPH_SPEC: &str =
    "graph_load basic|Basic Craft|100|- |- |r_basic|0;adv|Advanced Tech|200|sample_a|basic|r_adv|2";

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 47,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, expected_revision: u64, text: &str) -> RawCmd {
    RawCmd {
        target: RESEARCH_ID.into(),
        player: 1,
        op,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    }
}

#[derive(Clone, Default)]
struct UnlockObs(Arc<Mutex<Vec<ResearchUnlocked>>>);

impl System for UnlockObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:research_obs"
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
        for (_, ev) in ctx.events::<ResearchUnlocked>() {
            if !g.contains(ev) {
                g.push(ev.clone());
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

struct ObsMod(UnlockObs);

impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:research_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

fn snap(w: &World) -> &ResearchSnapshot {
    w.snapshot::<ResearchSnapshot>().unwrap().1
}

#[test]
fn prereq_tier_gate_sample_pause_events_and_idle() {
    let obs = UnlockObs::default();
    let mut set = ModuleSet::new();
    set.add(ResearchModule).add(ObsMod(obs.clone()));
    let mut w = set.build(cfg(1)).unwrap();

    let r1 = w.submit(cmd(1, 0, GRAPH_SPEC)).unwrap().revision;
    let r2 = w.submit(cmd(2, r1, "compute_set 100")).unwrap().revision;
    let r3 = w.submit(cmd(3, r2, "tier_set 1")).unwrap().revision;
    let r4 = w
        .submit(cmd(4, r3, "material_add sample_a 1"))
        .unwrap()
        .revision;

    // 前置未完成、能级不足时不可入队 `adv`。
    assert!(w.submit(cmd(5, r4, "enqueue 1 adv")).is_err());

    let _ = w.submit(cmd(6, r4, "enqueue 1 basic")).unwrap();
    w.advance(1_000).unwrap();
    assert_eq!(w.dropped_events(), 0);
    let mid = snap(&w);
    assert_eq!(mid.done, vec!["basic".to_string()]);
    assert_eq!(mid.unlocked_recipes, vec!["r_basic".to_string()]);
    assert!(mid.active_jobs.is_empty());

    // 重复研究已完成项被拒且不扣样品；能级 1 仍无法开启 min_tier = 2 的 adv。
    let rev = w.snapshot::<ResearchSnapshot>().unwrap().0;
    assert!(w.submit(cmd(7, rev, "enqueue 1 basic")).is_err());
    assert!(w.submit(cmd(8, rev, "enqueue 1 adv")).is_err());
    assert_eq!(snap(&w).materials, vec![("sample_a".into(), 1)]);

    let rev = w.submit(cmd(9, rev, "tier_set 2")).unwrap().revision;
    let rev = w.submit(cmd(10, rev, "enqueue 2 adv")).unwrap().revision;
    // 样品已扣除，重复入队不会再次扣料；移除样品将暂停于 NoSample。
    assert!(w.submit(cmd(11, rev, "enqueue 3 adv")).is_err());
    assert!(snap(&w).materials.is_empty());

    let _ = w.submit(cmd(12, rev, "bench_sample 2 0")).unwrap();
    w.step().unwrap();
    assert_eq!(snap(&w).last_pauses, vec![(2, Pause::NoSample)]);

    let rev = w.snapshot::<ResearchSnapshot>().unwrap().0;
    let _ = w.submit(cmd(13, rev, "bench_sample 2 1")).unwrap();
    w.advance(2_000).unwrap();
    let done = snap(&w);
    assert_eq!(done.done_count, 2);
    assert_eq!(
        *obs.0.lock().unwrap(),
        vec![
            ResearchUnlocked {
                research_id: "basic".into(),
                unlocks: vec!["r_basic".into()],
            },
            ResearchUnlocked {
                research_id: "adv".into(),
                unlocks: vec!["r_adv".into()],
            },
        ]
    );

    // 能级门禁判决接口检查。
    let rev = w.snapshot::<ResearchSnapshot>().unwrap().0;
    let ok = w
        .submit(cmd(14, rev, "gate_check press 2 2 2 4 2 1"))
        .unwrap();
    assert_eq!(ok.output, vec![0]);
    let over = w
        .submit(cmd(15, ok.revision, "gate_check press 2 2 2 2 3 1"))
        .unwrap();
    assert_eq!(over.output, vec![3]);

    // 无任务时进入空闲唤醒状态。
    let mut plain = ModuleSet::new();
    plain.add(ResearchModule);
    let mut idle_w = plain.build(cfg(1)).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 0);
}

fn drive(threads: usize, segmented: bool) -> (u64, ResearchSnapshot) {
    let mut set = ModuleSet::new();
    set.add(ResearchModule);
    let mut w = set.build(cfg(threads)).unwrap();
    let r1 = w.submit(cmd(1, 0, GRAPH_SPEC)).unwrap().revision;
    let r2 = w.submit(cmd(2, r1, "compute_set 50")).unwrap().revision;
    let r3 = w.submit(cmd(3, r2, "tier_set 2")).unwrap().revision;
    let r4 = w
        .submit(cmd(4, r3, "material_add sample_a 1"))
        .unwrap()
        .revision;
    let _ = w.submit(cmd(5, r4, "enqueue 1 basic")).unwrap();
    if segmented {
        for _ in 0..40 {
            w.step().unwrap();
        }
    } else {
        w.advance(2_000).unwrap();
    }
    let rev = w.snapshot::<ResearchSnapshot>().unwrap().0;
    let _ = w.submit(cmd(6, rev, "enqueue 2 adv")).unwrap();
    w.advance(1_000).unwrap();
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
    set.add(ResearchModule);
    let mut w = set.build(cfg(1)).unwrap();
    let first = w.submit(cmd(1, 0, GRAPH_SPEC)).unwrap();
    let replay = w.submit(cmd(1, 0, GRAPH_SPEC)).unwrap();
    assert_eq!(first, replay);
    assert!(w.submit(cmd(1, 0, "tier_set 1")).is_err());

    let rev = first.revision;
    assert!(w.submit(cmd(2, rev, "")).is_err());
    assert!(w.submit(cmd(3, rev, "unknown 1")).is_err());
    assert!(w.submit(cmd(4, rev, "tier_set 8")).is_err());
    assert!(w.submit(cmd(5, rev, "material_add x 0")).is_err());
}

#[test]
fn save_restore_and_disable_module() {
    let mut sys = ResearchSystem::empty();
    sys.command(0, GRAPH_SPEC.as_bytes()).unwrap();
    sys.command(0, b"compute_set 80").unwrap();
    sys.command(0, b"tier_set 2").unwrap();
    sys.command(0, b"material_add sample_a 2").unwrap();
    sys.command(0, b"enqueue 1 basic").unwrap();
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[0xFF, 0x00]).is_err());

    let mut trimmed = ModuleSet::new();
    trimmed
        .add(ResearchModule)
        .add(ObsMod(UnlockObs::default()))
        .disable(RESEARCH_ID);
    let mut dw = trimmed.build(cfg(1)).unwrap();
    dw.advance(200).unwrap();
    assert!(dw.snapshot::<ResearchSnapshot>().is_none());
    assert_eq!(*dw.snapshot::<usize>().unwrap().1, 0);
}
