//! 温室站点：补给后作物成熟进收获仓，取出的种子下次播种优先用掉，存读后继续。
use mw_mod_farm::{
    GreenhouseSnapshot, GreenhouseStationModule, GreenhouseView, GREENHOUSE_STATION_ID,
};
use mw_runtime::{BlockPos, MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

const AT: &str = "0 0 0";

fn world() -> World {
    ModuleSet::new()
        .add(GreenhouseStationModule)
        .build(WorldConfig::default())
        .unwrap()
}
fn submit(w: &mut World, op: u64, line: &str) -> bool {
    let c = RawCmd {
        target: GREENHOUSE_STATION_ID.into(),
        expected_revision: w.snapshot::<GreenhouseSnapshot>().unwrap().0,
        op,
        player: 2,
        payload: line.as_bytes().to_vec(),
    };
    w.submit(c).is_ok()
}
fn view(w: &World) -> &GreenhouseView {
    &w.snapshot::<GreenhouseSnapshot>().unwrap().1[&BlockPos::new(0, 0, 0)]
}

#[test]
fn crops_grow_into_the_bin_and_extracted_seeds_are_sown_first() {
    let mut w = world();
    assert!(submit(&mut w, 1, &format!("place {AT} 3")));
    assert!(!submit(&mut w, 2, &format!("controller {AT} 4")));
    assert!(submit(&mut w, 3, &format!("supply {AT} 40 1000000")));
    assert!(submit(&mut w, 4, &format!("plant {AT}")));
    assert_eq!(view(&w).farm.slots.len(), 1);
    w.advance(3_600_000).unwrap();
    assert!(view(&w).farm.outputs["base:produce_wheat"] > 0);
    assert!(submit(&mut w, 5, &format!("extract {AT} base:crop_wheat")));
    assert_eq!(view(&w).farm.seeds.values().sum::<u64>(), 1);
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut r = world();
    r.load(&mut store).unwrap();
    assert_eq!(view(&r).farm, view(&w).farm);
    assert!(submit(&mut r, 6, &format!("plant {AT}")));
    assert!(view(&r).farm.seeds.is_empty());
    assert_eq!(view(&r).farm.slots.len(), 2);
}

#[test]
fn wheat_seeds_move_between_the_bag_and_the_seed_bank() {
    let mut w = world();
    assert!(submit(&mut w, 1, &format!("place {AT} 3")));
    assert!(!submit(&mut w, 2, &format!("store {AT} seed_rye 1")));
    assert!(submit(&mut w, 3, &format!("store {AT} seed_wheat 2")));
    assert_eq!(view(&w).farm.seeds.values().sum::<u64>(), 2);
    assert!(submit(&mut w, 4, &format!("unbank {AT}")));
    assert_eq!(view(&w).farm.seeds.values().sum::<u64>(), 1);
    assert_eq!(view(&w).farm.outputs["base:seed_wheat"], 1);
}

/// 手算：能存 8,000 毫升；一株小麦暖一个阶段用 250，用掉这么多才再要，正好要 250。
#[test]
fn warm_water_is_stored_asked_for_again_once_used_and_saved() {
    use mw_runtime::sites::supply_link::Piped;
    let mut w = world();
    assert!(submit(&mut w, 1, &format!("place {AT} 3")));
    assert_eq!(view(&w).thirst(), Some(("warm_water", 8_000)));
    assert!(!submit(&mut w, 2, &format!("pour {AT} steam 10")));
    assert!(!submit(&mut w, 2, &format!("pour {AT} warm_water 8001")));
    assert!(submit(&mut w, 2, &format!("pour {AT} warm_water 8000")));
    assert_eq!(view(&w).thirst(), None);
    assert!(submit(&mut w, 3, &format!("supply {AT} 40 1000000")));
    assert!(submit(&mut w, 4, &format!("plant {AT}")));
    assert_eq!(view(&w).thirst(), Some(("warm_water", 250)));
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut r = world();
    r.load(&mut store).unwrap();
    assert_eq!(view(&r).farm.stock.warm_ml, 7_750);
}
