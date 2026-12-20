//! 手算露天阶段时间、温室产量与野生再生；同一杂交记录跨单机、并行、停用重载。
use mw_crops::PlotState;
use mw_mod_farm::{FarmModule, FarmSnapshot, Pos, FARM_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(FarmModule)
        .build(WorldConfig {
            threads,
            seed: 0,
            tick_ms: if threads == 1 { 50 } else { 1000 },
        })
        .unwrap()
}
fn submit(w: &mut World, op: u64, line: &str) -> bool {
    let c = RawCmd {
        target: FARM_ID.into(),
        expected_revision: w.snapshot::<FarmSnapshot>().unwrap().0,
        op,
        player: 2,
        payload: line.as_bytes().to_vec(),
    };
    let Ok(r) = w.submit(c.clone()) else {
        return false;
    };
    assert_eq!(w.submit(c).unwrap(), r);
    true
}
fn view(w: &World) -> &FarmSnapshot {
    w.snapshot::<FarmSnapshot>().unwrap().1
}
#[test]
fn timed_plots_and_house() {
    let mut w = world(1);
    assert!(submit(&mut w, 1, "plant 1 base:crop_wheat"));
    assert!(submit(&mut w, 2, "greenhouse 0 base:crop_wheat 4"));
    assert!(view(&w).slots[&0].1.is_none());
    assert!(submit(&mut w, 3, "supply 1 200"));
    assert!(submit(&mut w, 4, "wild berry"));
    assert_eq!(view(&w).outputs["base:produce_berry"], 3);
    assert_eq!(view(&w).slots[&0].1, Some(54546));
    w.advance(218183).unwrap();
    assert!(!submit(&mut w, 5, "harvest 1"));
    w.advance(1).unwrap();
    assert_eq!(view(&w).plots[&Pos::slot(1)].state, PlotState::Mature);
    assert_eq!(view(&w).outputs["base:produce_wheat"], 6);
    assert_eq!(view(&w).stock.water_micro, 0);
    assert!(submit(&mut w, 6, "harvest 1"));
    assert_eq!(view(&w).outputs["base:produce_wheat"], 7);
    w.advance(381815).unwrap();
    assert!(!submit(&mut w, 7, "wild berry"));
    w.advance(1).unwrap();
    assert!(submit(&mut w, 8, "wild berry"));
    assert_eq!(view(&w).outputs["base:produce_berry"], 6);
    let before = w.digest();
    assert!(!submit(&mut w, 9, "weather 9 0 off"));
    assert_eq!(w.digest(), before);
}
#[test]
fn cross_is_stable_and_persists() {
    let mut baseline = None;
    for threads in [1, 2, 4, 8] {
        let mut w = world(threads);
        for (i, line) in [
            "plant 0 base:crop_wheat",
            "plant 2 base:crop_rye",
            "cross 1",
            "greenhouse 3 base:crop_berry 5",
            "supply 5 2000",
        ]
        .iter()
        .enumerate()
        {
            assert!(submit(&mut w, i as u64 + 1, line));
        }
        if threads == 1 {
            w.advance(12_000_000).unwrap();
        } else {
            w.advance(99_999).unwrap();
            let mut store = MemoryStore::default();
            w.save(&mut store).unwrap();
            let mut off = ModuleSet::new()
                .add(FarmModule)
                .disable(FARM_ID)
                .build(WorldConfig::default())
                .unwrap();
            off.load(&mut store).unwrap();
            off.save(&mut store).unwrap();
            assert!(off.snapshot::<FarmSnapshot>().is_none());
            off.step().unwrap();
            let mut b = world(threads);
            b.load(&mut store).unwrap();
            assert_eq!(w.digest(), b.digest());
            b.advance(11_900_001).unwrap();
            w = b;
        }
        assert!(view(&w).plots.contains_key(&Pos::slot(1)));
        assert_eq!(*baseline.get_or_insert(w.digest()), w.digest());
    }
}

#[test]
fn independent_wild_spots_regrow_withdraw_and_reload_at_due_time() {
    let mut w = world(1);
    for name in ["base:fiber", "base:produce_berry"] {
        assert!(w.handle("item", name).is_some());
    }
    assert!(submit(&mut w, 1, "wild fiber"));
    assert!(submit(&mut w, 2, "wild berry"));
    assert_eq!(view(&w).ready_at, [600_000, 900_000]);
    assert_eq!(view(&w).outputs["base:fiber"], 2);
    assert!(submit(&mut w, 3, "take base:fiber 1"));
    let before = w.digest();
    assert!(!submit(&mut w, 4, "take base:fiber 2"));
    assert_eq!(before, w.digest());
    w.advance(600_000).unwrap();
    assert!(submit(&mut w, 5, "wild berry"));
    w.advance(299_999).unwrap();
    let mut save = MemoryStore::default();
    w.save(&mut save).unwrap();
    let mut resumed = world(8);
    resumed.load(&mut save).unwrap();
    for w in [&mut w, &mut resumed] {
        let before = w.digest();
        assert!(!submit(w, 6, "wild fiber"));
        assert_eq!(before, w.digest());
        w.advance(1).unwrap();
        assert!(submit(w, 7, "wild fiber"));
        assert_eq!(view(w).ready_at, [1_200_000, 1_800_000]);
        assert_eq!(view(w).outputs["base:fiber"], 3);
        assert!(submit(w, 8, "take base:fiber 3"));
        assert!(submit(w, 9, "take base:produce_berry 6"));
        assert!(view(w).outputs.is_empty());
    }
    assert_eq!(w.digest(), resumed.digest());
}

#[test]
fn harvest_a_cross_and_replenish_a_blocked_greenhouse() {
    let mut w = world(1);
    for (op, text) in [
        "plant 0 base:crop_wheat",
        "plant 2 base:crop_rye",
        "cross 1",
        "greenhouse 3 base:crop_wheat 4",
        "supply 1 200",
    ]
    .iter()
    .enumerate()
    {
        assert!(submit(&mut w, op as u64 + 1, text));
    }
    w.advance(12_000_000).unwrap();
    let child = view(&w).plots[&Pos::slot(1)].clone();
    assert_eq!(child.state, PlotState::Mature);
    assert_eq!(view(&w).slots[&3].1, None);
    assert_eq!(view(&w).outputs["base:produce_wheat"], 6);
    assert!(submit(&mut w, 6, "take base:produce_wheat 6"));
    assert!(submit(&mut w, 7, "harvest 1"));
    assert_eq!(view(&w).plots[&Pos::slot(1)].traits, child.traits);
    assert!(matches!(
        view(&w).plots[&Pos::slot(1)].state,
        PlotState::Growing { .. }
    ));
    let product = child.id.replace("base:crop_", "base:produce_");
    let count = view(&w).outputs[&product];
    assert!(count > 0);
    assert!(submit(&mut w, 8, &format!("take {product} {count}")));
    assert!(submit(&mut w, 9, "supply 1 200"));
    assert_eq!(view(&w).slots[&3].1, Some(12_054_546));
    w.advance(218_184).unwrap();
    assert_eq!(view(&w).outputs["base:produce_wheat"], 7);
    assert_eq!(view(&w).stock.water_micro, 0);
}
