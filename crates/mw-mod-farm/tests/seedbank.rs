//! 种子库：取种得 0、0、0 种子，杂交与定向杂交扣肥料，播种带性状入田，存档往返一致。
use mw_mod_farm::{FarmModule, FarmSnapshot, FARM_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(FarmModule)
        .build(WorldConfig {
            threads,
            seed: 7,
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
const WHEAT: &str = "base:crop_wheat";

/// 种两茬小麦并收获，让收获仓里至少有两份收获物。
fn with_harvest() -> World {
    let mut w = world(1);
    assert!(submit(&mut w, 1, &format!("plant 0 {WHEAT}")));
    w.advance(3_600_000).unwrap();
    assert!(submit(&mut w, 2, "harvest 0"));
    assert!(submit(&mut w, 3, "clear 0"));
    assert!(submit(&mut w, 4, &format!("plant 0 {WHEAT}")));
    w.advance(7_200_000).unwrap();
    assert!(submit(&mut w, 5, "harvest 0"));
    w
}

#[test]
fn extract_needs_a_harvest_and_gives_plain_seed() {
    let mut w = world(1);
    assert!(!submit(&mut w, 11, &format!("extract {WHEAT}")));
    let mut w2 = with_harvest();
    let before: u64 = view(&w2).outputs.values().sum();
    assert!(before > 0);
    assert!(submit(&mut w2, 13, &format!("extract {WHEAT}")));
    assert_eq!(view(&w2).outputs.values().sum::<u64>(), before - 1);
    assert_eq!(view(&w2).seeds[&(WHEAT.to_string(), 0, 0, 0)], 1);
}

#[test]
fn breeding_spends_fertilizer_and_parents_stay() {
    let mut w = with_harvest();
    assert!(submit(&mut w, 13, &format!("extract {WHEAT}")));
    assert!(submit(&mut w, 14, &format!("extract {WHEAT}")));
    let pair = format!("breed {WHEAT} 0 0 0 {WHEAT} 0 0 0");
    assert!(!submit(&mut w, 15, &pair), "没有肥料不能杂交");
    assert!(submit(&mut w, 16, "supply 3 0"));
    assert!(submit(&mut w, 17, &pair));
    assert_eq!(view(&w).stock.fertilizer, 2);
    let total: u64 = view(&w).seeds.values().sum();
    assert_eq!(total, 3, "亲本不消耗，子代入库");
    // 没有的种子不能当亲本。
    assert!(!submit(
        &mut w,
        18,
        &format!("breed {WHEAT} 9 9 9 {WHEAT} 0 0 0")
    ));
}

#[test]
fn sow_plants_with_traits_and_reload_matches() {
    let mut w = with_harvest();
    assert!(submit(&mut w, 13, &format!("extract {WHEAT}")));
    assert!(!submit(&mut w, 14, &format!("sow 1 {WHEAT} 5 5 5")));
    assert!(submit(&mut w, 15, &format!("sow 1 {WHEAT} 0 0 0")));
    assert!(view(&w).seeds.is_empty());
    let plot = view(&w).plots.values().find(|p| p.traits.growth == 0);
    assert!(plot.is_some(), "播下的种子带 0 性状");
    let mut store = MemoryStore::default();
    assert!(submit(&mut w, 16, &format!("extract {WHEAT}")));
    w.save(&mut store).unwrap();
    let mut r = world(8);
    r.load(&mut store).unwrap();
    assert_eq!(view(&r).seeds, view(&w).seeds);
    assert_eq!(view(&r).plots, view(&w).plots);
}
