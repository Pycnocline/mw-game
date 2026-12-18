//! 装备、背包与照明接线模块（mw-mod-gear）契约测试。

use mw_mod_gear::{
    BagTier, Darkness, GearModule, GearSnapshot, GearSystem, Shape, ToolEvent, GEAR_ID,
};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 59,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, expected_revision: u64, text: &str) -> RawCmd {
    RawCmd {
        target: GEAR_ID.into(),
        player: 1,
        op,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    }
}

#[derive(Clone, Default)]
struct GearObs(Arc<Mutex<Vec<ToolEvent>>>);

impl System for GearObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:gear_obs"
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
        for (_, ev) in ctx.events::<ToolEvent>() {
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

struct ObsMod(GearObs);

impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:gear_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

fn snap(w: &World) -> &GearSnapshot {
    w.snapshot::<GearSnapshot>().unwrap().1
}

#[test]
fn tools_bags_lamps_darkness_and_idle() {
    let obs = GearObs::default();
    let mut set = ModuleSet::new();
    set.add(GearModule).add(ObsMod(obs.clone()));
    let mut w = set.build(cfg(1)).unwrap();

    // 燧石不可作握柄；铁镐（木柄+木箍）最大耐久为 350 * 100 / 100 = 350。
    assert!(w
        .submit(cmd(1, 0, "tool_craft 1 pickaxe iron flint wood"))
        .is_err());
    let mut rev = w
        .submit(cmd(2, 0, "tool_craft 1 pickaxe iron wood wood"))
        .unwrap()
        .revision;
    let u1 = w.submit(cmd(3, rev, "tool_use 1 400")).unwrap();
    assert_eq!(u32::from_le_bytes(u1.output.try_into().unwrap()), 0);
    let rep = w.submit(cmd(4, u1.revision, "tool_repair 1 2")).unwrap();
    assert_eq!(u32::from_le_bytes(rep.output.try_into().unwrap()), 174);
    rev = rep.revision;

    // 背包设置过滤与吸收，允许扩容、禁止降级。
    for (idx, row) in [
        "bag_add 1 cloth",
        "bag_filter 1 ore,coal",
        "bag_absorb 1 ore 80 64",
        "bag_upgrade 1 leather",
    ]
    .iter()
    .enumerate()
    {
        rev = w.submit(cmd((idx + 5) as u64, rev, row)).unwrap().revision;
    }
    assert!(w.submit(cmd(9, rev, "bag_upgrade 1 cloth")).is_err());

    // 泛光灯开启推进 2 秒消耗 10 能量，暗度只降不升，随后关灯进入空闲。
    rev = w
        .submit(cmd(10, rev, "lamp_add 1 2 0 5 0 east"))
        .unwrap()
        .revision;
    rev = w.submit(cmd(11, rev, "lamp_switch 1 1")).unwrap().revision;
    rev = w
        .submit(cmd(12, rev, "darkness_set black"))
        .unwrap()
        .revision;
    assert!(w.submit(cmd(13, rev, "darkness_set dim")).is_err());
    w.advance(2_000).unwrap();
    assert_eq!(w.dropped_events(), 0);
    let mid = snap(&w);
    assert_eq!(mid.tools[0].shape, Shape::Pickaxe);
    assert!(!mid.tools[0].broken);
    assert_eq!(mid.tools[0].wear, 176);
    assert_eq!(mid.bags[0].tier, BagTier::Leather);
    assert_eq!(mid.bags[0].item_total, 80);
    assert_eq!(mid.lamps[0].energy_used, 10);
    assert!(mid.lamps[0].lit_count > 10);
    assert_eq!(mid.darkness, Darkness::Black);
    assert_eq!(mid.min_outdoors, 0);
    assert_eq!(obs.0.lock().unwrap().len(), 2);

    let mut plain = ModuleSet::new();
    plain.add(GearModule);
    let mut idle_w = plain.build(cfg(1)).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 0);
    let _ = idle_w.submit(cmd(1, 0, "lamp_add 1 1 0 0 0 up")).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 1);
    assert_eq!(idle_w.step().unwrap().systems_run, 0);
    let rev = idle_w.snapshot::<GearSnapshot>().unwrap().0;
    let _ = idle_w.submit(cmd(2, rev, "lamp_switch 1 1")).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 1);
    let rev = idle_w.snapshot::<GearSnapshot>().unwrap().0;
    let _ = idle_w.submit(cmd(3, rev, "lamp_switch 1 0")).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 1);
    assert_eq!(idle_w.step().unwrap().systems_run, 0);
}

fn drive(threads: usize, segmented: bool) -> (u64, GearSnapshot) {
    let mut set = ModuleSet::new();
    set.add(GearModule);
    let mut w = set.build(cfg(threads)).unwrap();
    let mut rev = w
        .submit(cmd(1, 0, "tool_craft 1 hammer bronze iron bronze"))
        .unwrap()
        .revision;
    for (idx, row) in [
        "tool_use 1 40",
        "bag_add 1 cloth",
        "bag_filter 1 ingot",
        "bag_absorb 1 ingot 30 64",
        "lamp_add 1 2 0 10 0 north",
        "lamp_switch 1 1",
    ]
    .iter()
    .enumerate()
    {
        rev = w.submit(cmd((idx + 2) as u64, rev, row)).unwrap().revision;
    }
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
    set.add(GearModule);
    let mut w = set.build(cfg(1)).unwrap();
    let first = w.submit(cmd(1, 0, "bag_add 1 cloth")).unwrap();
    let replay = w.submit(cmd(1, 0, "bag_add 1 cloth")).unwrap();
    assert_eq!(first, replay);
    assert!(w.submit(cmd(1, 0, "bag_add 1 leather")).is_err());

    let rev = first.revision;
    assert!(w.submit(cmd(2, rev, "")).is_err());
    assert!(w.submit(cmd(3, rev, "unknown 1")).is_err());
    assert!(w.submit(cmd(4, rev, "tool_use 1 0")).is_err());
    assert!(w.submit(cmd(5, rev, "lamp_add 1 3 0 0 0 up")).is_err());
    assert!(w.submit(cmd(6, rev, "darkness_set bright")).is_err());
}

#[test]
fn save_restore_and_disable_module() {
    let mut sys = GearSystem::empty();
    sys.command(0, b"tool_craft 1 axe steel iron bronze")
        .unwrap();
    sys.command(0, b"tool_use 1 100").unwrap();
    sys.command(0, b"bag_add 1 leather").unwrap();
    sys.command(0, b"bag_filter 1 wood").unwrap();
    sys.command(0, b"bag_absorb 1 wood 16 64").unwrap();
    sys.command(0, b"lamp_add 1 2 1 2 3 west").unwrap();
    sys.command(0, b"darkness_set dim").unwrap();
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[0xFF, 0x02]).is_err());

    let mut trimmed = ModuleSet::new();
    trimmed
        .add(GearModule)
        .add(ObsMod(GearObs::default()))
        .disable(GEAR_ID);
    let mut dw = trimmed.build(cfg(1)).unwrap();
    dw.advance(200).unwrap();
    assert!(dw.snapshot::<GearSnapshot>().is_none());
    assert_eq!(*dw.snapshot::<usize>().unwrap().1, 0);
}
