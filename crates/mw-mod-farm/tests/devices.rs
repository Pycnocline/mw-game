//! 被动农区机器：按各自周期产出、吃饲料、到上限停；周围方块不对就不产。期望值按分片周期手算。
use mw_mod_farm::{FarmDeviceSnapshot, FarmDeviceView, FarmDevicesModule, FARM_DEVICES_ID};
use mw_runtime::{BlockPos, MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

const AT: &str = "1 2 3";

fn world() -> World {
    ModuleSet::new()
        .add(FarmDevicesModule)
        .build(WorldConfig::default())
        .unwrap()
}
fn submit(w: &mut World, op: u64, line: &str) -> bool {
    let c = RawCmd {
        target: FARM_DEVICES_ID.into(),
        expected_revision: w.snapshot::<FarmDeviceSnapshot>().unwrap().0,
        op,
        player: 2,
        payload: line.as_bytes().to_vec(),
    };
    w.submit(c).is_ok()
}
fn view(w: &World) -> &FarmDeviceView {
    &w.snapshot::<FarmDeviceSnapshot>().unwrap().1[&BlockPos::new(1, 2, 3)]
}
/// 放下机器并用同一个名字答复它要看的每一格。
fn place(kind: &str, around: &str, cells: usize) -> World {
    let mut w = world();
    assert!(submit(&mut w, 1, &format!("place {AT} {kind}")));
    if cells > 0 {
        let names = vec![around; cells].join(" ");
        assert!(submit(&mut w, 2, &format!("world {AT} 0 {names}")));
    }
    w
}

#[test]
fn small_pond_makes_one_fish_per_six_minutes_while_fed() {
    let mut w = place("pond", "base:water", 9);
    assert!(submit(&mut w, 3, &format!("feed {AT} 2")));
    w.advance(359_000).unwrap();
    assert_eq!(view(&w).pending, 0);
    w.advance(1_000).unwrap();
    assert_eq!((view(&w).pending, view(&w).supply), (1, 1));
    w.advance(3_600_000).unwrap();
    assert_eq!((view(&w).pending, view(&w).supply), (2, 0));
}

#[test]
fn large_pond_needs_water_on_all_25_cells_and_two_quarters() {
    let mut dry = place("large_pond", "other", 25);
    assert!(submit(&mut dry, 3, &format!("feed {AT} 4")));
    dry.advance(600_000).unwrap();
    assert!(!view(&dry).placed_well);
    assert_eq!(view(&dry).pending, 0);
    let mut w = place("large_pond", "base:water", 25);
    assert!(submit(&mut w, 3, &format!("feed {AT} 2")));
    w.advance(120_000).unwrap();
    assert_eq!((view(&w).pending, view(&w).supply), (1, 0));
}

#[test]
fn trap_and_sap_tap_stop_at_four() {
    for (kind, around, cells) in [("trap", "base:water", 5), ("sap_tap", "base:log_maple", 4)] {
        let mut w = place(kind, around, cells);
        w.advance(1_200_000).unwrap();
        assert_eq!(view(&w).pending, 2, "{kind}");
        w.advance(6_000_000).unwrap();
        assert_eq!(view(&w).pending, 4, "{kind}");
        assert!(submit(&mut w, 3, &format!("take {AT}")));
        assert_eq!(view(&w).pending, 0);
    }
}

#[test]
fn nursery_uses_two_different_saplings_and_water_and_survives_reload() {
    let mut w = place("nursery", "", 0);
    let same = format!("load {AT} base:sapling_oak base:sapling_oak");
    assert!(!submit(&mut w, 2, &same));
    let two = format!("load {AT} base:sapling_oak base:sapling_pine");
    assert!(submit(&mut w, 3, &two));
    w.advance(200_000).unwrap();
    assert_eq!(view(&w).pending, 0, "没有水不开工");
    assert!(submit(&mut w, 4, &format!("water {AT} 1")));
    w.advance(90_000).unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut r = world();
    r.load(&mut store).unwrap();
    r.advance(90_000).unwrap();
    assert_eq!((view(&r).pending, view(&r).supply), (1, 0));
}

#[test]
fn rain_catcher_fills_only_while_raining_up_to_sixteen_quarters() {
    let mut w = place("rain_catcher", "", 0);
    w.advance(300_000).unwrap();
    assert_eq!(view(&w).pending, 0);
    assert!(submit(&mut w, 2, &format!("rain {AT} 1")));
    w.advance(90_000).unwrap();
    assert_eq!(view(&w).pending, 3);
    w.advance(3_600_000).unwrap();
    assert_eq!(view(&w).pending, 16);
    assert!(submit(&mut w, 3, &format!("take {AT}")));
    assert!(submit(&mut w, 4, &format!("rain {AT} 0")));
    w.advance(90_000).unwrap();
    assert_eq!(view(&w).pending, 0);
}
