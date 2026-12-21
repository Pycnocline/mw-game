//! 农场管理器：边框定农区大小，补种扣 1 份肥、收获扣 30 微份水，缺水不收、缺肥不补，按区种作物与树。
use mw_mod_farm::{FarmManagerModule, FarmManagerSnapshot, FarmManagerView, FARM_MANAGER_ID};
use mw_runtime::{BlockPos, MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

const AT: &str = "0 0 0";

fn world() -> World {
    ModuleSet::new()
        .add(FarmManagerModule)
        .build(WorldConfig::default())
        .unwrap()
}
fn submit(w: &mut World, op: u64, line: &str) -> bool {
    let c = RawCmd {
        target: FARM_MANAGER_ID.into(),
        expected_revision: w.snapshot::<FarmManagerSnapshot>().unwrap().0,
        op,
        player: 2,
        payload: line.as_bytes().to_vec(),
    };
    w.submit(c).is_ok()
}
fn view(w: &World) -> &FarmManagerView {
    &w.snapshot::<FarmManagerSnapshot>().unwrap().1[&BlockPos::new(0, 0, 0)]
}
/// 放下管理器并答复边框：东、南两边各连 `run` 格边框（边长 run+1）。
fn placed(run: usize) -> World {
    let mut w = world();
    assert!(submit(&mut w, 1, &format!("place {AT}")));
    let names: Vec<&str> = (0..56)
        .map(|i| {
            let (dir, step) = (i / 14, i % 14);
            if (dir == 0 || dir == 2) && step < run {
                "base:farm_frame"
            } else {
                "other"
            }
        })
        .collect();
    assert!(submit(
        &mut w,
        2,
        &format!("world {AT} 0 {}", names.join(" "))
    ));
    w
}

#[test]
fn frame_length_sets_the_area_between_five_and_fifteen() {
    assert_eq!(view(&placed(3)).cells, 0);
    assert_eq!(view(&placed(4)).cells, 9);
    assert_eq!(view(&placed(14)).cells, 169);
}

#[test]
fn replant_costs_fertilizer_and_harvest_costs_water() {
    let mut w = placed(4);
    assert!(submit(&mut w, 3, &format!("module {AT} add crop")));
    assert!(submit(&mut w, 4, &format!("zone {AT} 0 base:crop_wheat")));
    assert_eq!(view(&w).planted, 0, "没有肥料不补种");
    assert!(submit(&mut w, 5, &format!("supply {AT} 9 0")));
    assert_eq!((view(&w).planted, view(&w).fertilizer), (9, 0));
    w.advance(3_600_000).unwrap();
    assert!(view(&w).outputs.is_empty(), "没有水不收");
    assert!(submit(&mut w, 6, &format!("supply {AT} 0 90")));
    // 90 微份水只够收 3 格，空出的格子没肥不补。
    assert_eq!((view(&w).planted, view(&w).water_micro), (6, 0));
    assert!(view(&w).outputs["base:produce_wheat"] > 0);
}

#[test]
fn zones_split_the_area_and_trees_give_logs_and_saplings_after_reload() {
    let mut w = placed(4);
    assert!(submit(&mut w, 3, &format!("module {AT} add crop")));
    assert!(submit(&mut w, 4, &format!("module {AT} add tree")));
    assert!(!submit(&mut w, 5, &format!("zone {AT} 0 base:sapling_oak")));
    assert!(submit(&mut w, 6, &format!("zone {AT} 1 base:sapling_oak")));
    assert!(submit(&mut w, 7, &format!("supply {AT} 4 1000")));
    // 9 格分两区：0 至 4 归作物区（没选作物），5 至 8 归林木区。
    assert_eq!(view(&w).planted, 4);
    w.advance(100_000).unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut r = world();
    r.load(&mut store).unwrap();
    r.advance(200_000).unwrap();
    let v = view(&r);
    assert_eq!(v.outputs["base:log"], 16);
    assert_eq!(v.outputs["base:sapling_oak"], 4);
    assert_eq!((v.water_micro, v.planted), (880, 0));
}
