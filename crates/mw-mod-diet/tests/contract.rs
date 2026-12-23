//! 饮食与厨房接线模块（mw-mod-diet）契约测试。

use mw_mod_diet::{
    DietModule, DietSnapshot, DietSystem, DishCooked, Intensity, MealEaten, DIET_ID,
};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 53,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, expected_revision: u64, text: &str) -> RawCmd {
    RawCmd {
        target: DIET_ID.into(),
        player: 1,
        op,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    }
}

#[derive(Clone, Default)]
struct DietObs {
    meals: Arc<Mutex<Vec<MealEaten>>>,
    cooked: Arc<Mutex<Vec<DishCooked>>>,
}

impl System for DietObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:diet_obs"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut any = false;
        let mut mg = self.meals.lock().unwrap();
        for (_, ev) in ctx.events::<MealEaten>() {
            if !mg.contains(ev) {
                mg.push(ev.clone());
                any = true;
            }
        }
        drop(mg);
        let mut cg = self.cooked.lock().unwrap();
        for (_, ev) in ctx.events::<DishCooked>() {
            if !cg.contains(ev) {
                cg.push(*ev);
                any = true;
            }
        }
        drop(cg);
        if any {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> usize {
        self.meals.lock().unwrap().len() + self.cooked.lock().unwrap().len()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}

struct ObsMod(DietObs);

impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:diet_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

fn snap(w: &World) -> &DietSnapshot {
    w.snapshot::<DietSnapshot>().unwrap().1
}

#[test]
fn hunger_nutrients_variety_kitchen_and_idle() {
    let mut idle_set = ModuleSet::new();
    idle_set.add(DietModule);
    let mut idle_w = idle_set.build(cfg(1)).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 0);

    let obs = DietObs::default();
    let mut set = ModuleSet::new();
    set.add(DietModule).add(ObsMod(obs.clone()));
    let mut w = set.build(cfg(1)).unwrap();

    let _ = w.submit(cmd(1, 0, "player_join 1")).unwrap();
    w.advance(240_000).unwrap();
    assert_eq!(snap(&w).players[0].hunger_bar, 20, "饱食不再按时间被动衰减");

    let mut rev = w.snapshot::<DietSnapshot>().unwrap().0;
    let meals = [
        "eat 1 dish_bread 5 grain",
        "eat 1 dish_salad 5 produce",
        "eat 1 dish_steak 5 meat_egg",
        "eat 1 dish_cheese 5 dairy",
    ];
    for (idx, row) in meals.iter().enumerate() {
        rev = w.submit(cmd((idx + 2) as u64, rev, row)).unwrap().revision;
    }
    w.step().unwrap();
    assert_eq!(w.dropped_events(), 0);
    let p = &snap(&w).players[0];
    assert_eq!(p.nutrients, [50, 50, 50, 50]);
    assert_eq!(p.variety_distinct, 4);
    assert_eq!(p.variety_tier, 1);
    assert_eq!(p.buffs.regen, 20);
    assert_eq!(p.buffs.craft, 5);
    assert_eq!(obs.meals.lock().unwrap().len(), 4);

    // 难度只允许下调，不允许反向调高；厨房原子规划优先取橱柜再取随身背包。
    let mut rev = w.snapshot::<DietSnapshot>().unwrap().0;
    let seq = [
        "kitchen_water 500",
        "kitchen_process boil",
        "cabinet_add 0 0 0 2",
        "cabinet_put 0 0 0 0 rice 2",
        "bag_put 1 rice 1",
    ];
    for (idx, row) in seq.iter().enumerate() {
        rev = w.submit(cmd((idx + 10) as u64, rev, row)).unwrap().revision;
    }
    assert!(w.submit(cmd(20, rev, "cook 1 200 boil rice=4")).is_err());
    let cooked = w.submit(cmd(21, rev, "cook 1 200 boil rice=3")).unwrap();
    assert_eq!(u32::from_le_bytes(cooked.output.try_into().unwrap()), 3);
    let rev = cooked.revision;
    assert!(w.submit(cmd(22, rev, "intensity_set relaxed")).is_err());
    assert!(w.submit(cmd(23, rev, "intensity_set strict")).is_err());
    w.step().unwrap();
    assert_eq!(snap(&w).intensity, Intensity::Standard);
    assert_eq!(snap(&w).kitchen_water_micro, 300);
    assert_eq!(obs.cooked.lock().unwrap().len(), 1);
}

fn drive(threads: usize, segmented: bool) -> (u64, DietSnapshot) {
    let mut set = ModuleSet::new();
    set.add(DietModule);
    let mut w = set.build(cfg(threads)).unwrap();
    let mut rev = w.submit(cmd(1, 0, "player_join 1")).unwrap().revision;
    rev = w
        .submit(cmd(2, rev, "eat 1 porridge 4 grain"))
        .unwrap()
        .revision;
    rev = w.submit(cmd(3, rev, "kitchen_water 400")).unwrap().revision;
    rev = w
        .submit(cmd(4, rev, "kitchen_process bake"))
        .unwrap()
        .revision;
    rev = w.submit(cmd(5, rev, "bag_put 1 flour 2")).unwrap().revision;
    let _ = w.submit(cmd(6, rev, "cook 1 100 bake flour=2")).unwrap();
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
    set.add(DietModule);
    let mut w = set.build(cfg(1)).unwrap();
    let first = w.submit(cmd(1, 0, "player_join 1")).unwrap();
    let replay = w.submit(cmd(1, 0, "player_join 1")).unwrap();
    assert_eq!(first, replay);
    assert!(w.submit(cmd(1, 0, "player_join 2")).is_err());

    let rev = first.revision;
    assert!(w.submit(cmd(2, rev, "")).is_err());
    assert!(w.submit(cmd(3, rev, "unknown 1")).is_err());
    assert!(w.submit(cmd(4, rev, "rules_set 2 1")).is_err());
    assert!(w.submit(cmd(5, rev, "eat 1 soup 4 sugar")).is_err());
    assert!(w.submit(cmd(6, rev, "kitchen_water 0")).is_err());
}

#[test]
fn save_restore_and_disable_module() {
    let mut sys = DietSystem::empty();
    sys.command(0, b"player_join 1").unwrap();
    sys.command(0, b"eat 1 stew 6 produce,meat_egg").unwrap();
    sys.command(0, b"kitchen_water 300").unwrap();
    sys.command(0, b"kitchen_process boil").unwrap();
    sys.command(0, b"cabinet_add 1 2 3 1").unwrap();
    sys.command(0, b"cabinet_put 1 2 3 0 carrot 4").unwrap();
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[0xFF, 0x01]).is_err());

    let mut trimmed = ModuleSet::new();
    trimmed
        .add(DietModule)
        .add(ObsMod(DietObs::default()))
        .disable(DIET_ID);
    let mut dw = trimmed.build(cfg(1)).unwrap();
    dw.advance(200).unwrap();
    assert!(dw.snapshot::<DietSnapshot>().is_none());
    assert_eq!(*dw.snapshot::<usize>().unwrap().1, 0);
}
