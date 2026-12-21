//! 温室控制器档位：3 档 8 槽，4 档 32 槽；只在空温室换档，换档后平移上限随档位，读档后继续生长。
use mw_mod_farm::{FarmModule, FarmSnapshot, FARM_ID};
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
    w.submit(c).is_ok()
}

fn view(w: &World) -> &FarmSnapshot {
    w.snapshot::<FarmSnapshot>().unwrap().1
}

#[test]
fn tier_three_has_eight_slots_and_tier_four_has_thirty_two() {
    let mut w = world(1);
    assert_eq!(view(&w).tier, 3);
    assert!(!submit(&mut w, 1, "greenhouse 8 base:crop_wheat 1"));
    assert!(submit(&mut w, 2, "greenhouse 7 base:crop_wheat 1"));
    // 有作物时不能换控制器；平移上限 3 档为 1。
    assert!(!submit(&mut w, 3, "controller 4"));
    assert_eq!(view(&w).tier, 3);
    assert!(!submit(&mut w, 4, "shift 2 0"));
    let mut e = world(1);
    assert!(submit(&mut e, 1, "controller 4"));
    assert_eq!(view(&e).tier, 4);
    assert!(submit(&mut e, 2, "greenhouse 31 base:crop_wheat 1"));
    assert!(!submit(&mut e, 3, "greenhouse 32 base:crop_wheat 1"));
    assert!(submit(&mut e, 4, "shift 2 0"));
    assert!(!submit(&mut e, 5, "controller 5"));
}

#[test]
fn tier_four_keeps_growing_after_reload() {
    let mut w = world(1);
    assert!(submit(&mut w, 1, "controller 4"));
    assert!(submit(&mut w, 2, "greenhouse 31 base:crop_wheat 4"));
    assert!(submit(&mut w, 3, "supply 1 200"));
    w.advance(100_000).unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut resumed = world(8);
    resumed.load(&mut store).unwrap();
    assert_eq!(view(&resumed).tier, 4);
    for w in [&mut w, &mut resumed] {
        w.advance(400_000).unwrap();
    }
    assert_eq!(w.digest(), resumed.digest());
    assert_eq!(view(&w).slots[&31].0, "base:crop_wheat");
    // 与同一进度不读档直接推进一致：读档不重置进度。
    let mut straight = world(1);
    for (op, line) in [
        (1, "controller 4"),
        (2, "greenhouse 31 base:crop_wheat 4"),
        (3, "supply 1 200"),
    ] {
        assert!(submit(&mut straight, op, line));
    }
    straight.advance(500_000).unwrap();
    assert_eq!(straight.digest(), w.digest());
}
