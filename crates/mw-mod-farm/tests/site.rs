//! 宿主现场：按位置取气候，灌溉与降雨按有效区间合并；旧槽号存档读入并升到 v2。
use mw_crops::{CropTable, GhStock, Greenhouse, Plot, PlotState, RegenSpot, Soil, WILD_TRAITS};
use mw_genome::{Climate, Enc};
use mw_mod_farm::{FarmHosted, FarmModule, FarmSite, FarmSnapshot, Pos, FARM_ID};
use mw_runtime::{ModuleSet, RawCmd, System, World, WorldConfig};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

/// 灌溉恒有，降雨在 `rain_from` 之前恒无、之后恒有。
struct Site {
    irrigated: bool,
    rain_from: u64,
}
impl FarmSite for Site {
    fn climate(&self, _: Pos) -> Climate {
        Climate { temp: 2, humid: 1 }
    }
    fn irrigated(&self, _: Pos, _: u64) -> (bool, u64) {
        (self.irrigated, u64::MAX)
    }
    fn raining(&self, _: Pos, at: u64) -> (bool, u64) {
        if at < self.rain_from {
            (false, self.rain_from - 1)
        } else {
            (true, u64::MAX)
        }
    }
}
fn world(site: Site, threads: usize) -> World {
    ModuleSet::new()
        .add(FarmHosted(Arc::new(site)))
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

// 灌溉恒有时与全局有水的旧行为同刻成熟：见 contract.rs 手算的 218_184。
#[test]
fn irrigated_plot_at_any_position_matures_like_a_slot() {
    let far = Pos::new(100, 70, -5);
    for threads in [1, 8] {
        let mut w = world(
            Site {
                irrigated: true,
                rain_from: u64::MAX,
            },
            threads,
        );
        assert!(submit(&mut w, 1, "plant 100,70,-5 base:crop_wheat"));
        w.advance(218_183).unwrap();
        assert!(matches!(
            view(&w).plots[&far].state,
            PlotState::Growing { .. }
        ));
        w.advance(1).unwrap();
        assert_eq!(view(&w).plots[&far].state, PlotState::Mature);
    }
}

// 无灌溉时地块缺水停住，降雨自 100_000 毫秒起，停住的地块从雨起点重新开长。
#[test]
fn dry_plot_waits_for_rain_then_grows() {
    let pos = Pos::new(3, 64, 3);
    let mut w = world(
        Site {
            irrigated: false,
            rain_from: 100_000,
        },
        1,
    );
    assert!(submit(&mut w, 1, "plant 3,64,3 base:crop_wheat"));
    w.advance(99_999).unwrap();
    assert!(matches!(view(&w).plots[&pos].state, PlotState::Blocked(_)));
    w.advance(1).unwrap();
    assert!(matches!(
        view(&w).plots[&pos].state,
        PlotState::Growing { .. }
    ));
    w.advance(218_183).unwrap();
    assert!(matches!(
        view(&w).plots[&pos].state,
        PlotState::Growing { .. }
    ));
    w.advance(1).unwrap();
    assert_eq!(view(&w).plots[&pos].state, PlotState::Mature);
}

#[test]
fn tilled_soil_is_kept_by_clear_and_used_by_plant() {
    let mut w = world(
        Site {
            irrigated: true,
            rain_from: u64::MAX,
        },
        1,
    );
    let pos = Pos::new(-7, 10, 4);
    assert!(submit(&mut w, 1, "till -7,10,4"));
    assert!(!submit(&mut w, 2, "till -7,10,4"));
    assert_eq!(view(&w).tilled[&pos], 100);
    assert!(submit(&mut w, 3, "plant -7,10,4 base:crop_wheat"));
    assert!(view(&w).tilled.is_empty());
    assert!(submit(&mut w, 4, "feed -7,10,4"));
    let fed = view(&w).plots[&pos].nutrient;
    assert!(submit(&mut w, 5, "clear -7,10,4"));
    assert!(view(&w).plots.is_empty());
    assert_eq!(view(&w).tilled[&pos], fed);
    assert!(submit(&mut w, 6, "untill -7,10,4"));
    assert!(!submit(&mut w, 7, "untill -7,10,4"));
}

// 旧版 v1 以槽号保存：槽 21 即第 1 行第 5 列，读入后位于 (5, 0, 1)，重存为 v2 再读一致。
#[test]
fn v1_slots_import_to_the_slot_plane_and_resave_as_v4() {
    let farm = FarmModule::system(0).unwrap();
    let names: Vec<String> = CropTable::from_json(include_str!("../data/crops.json"))
        .unwrap()
        .defs
        .iter()
        .map(|c| c.id.clone())
        .collect();
    let mut e = Enc::new();
    e.u64(0).u64(0).u16(names.len() as u16);
    for n in &names {
        e.str(n);
    }
    e.u8(2).u8(1).u8(1);
    e.u16(1);
    let mut inner = Enc::new();
    Plot::plant(0, WILD_TRAITS, 0).encode(&mut inner);
    e.u8(21).str("").bytes(&inner.finish());
    Soil { nutrient: 77 }.encode(&mut e);
    e.u16(1).u8(3).u64(30_000);
    Greenhouse::new(3).encode(&mut e);
    GhStock::default().encode(&mut e);
    RegenSpot::default().encode(&mut e);
    RegenSpot::default().encode(&mut e);
    e.u32(0);
    let old = farm.restore(1, &e.finish()).unwrap();
    let snap = old.snapshot();
    assert_eq!(snap.plots[&Pos::new(5, 0, 1)].nutrient, 77);
    assert_eq!(snap.sticks[&Pos::slot(3)], 30_000);
    let again = old.restore(4, &old.save()).unwrap().snapshot();
    assert_eq!(again, snap);
}

struct Gate(Arc<AtomicBool>);
impl FarmSite for Gate {
    fn ready(&self, _: Pos) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    fn climate(&self, _: Pos) -> Climate {
        Climate { temp: 2, humid: 1 }
    }
    fn irrigated(&self, _: Pos, _: u64) -> (bool, u64) {
        (true, u64::MAX)
    }
    fn raining(&self, _: Pos, _: u64) -> (bool, u64) {
        (false, u64::MAX)
    }
}

// 读数未就绪的地块暂停成长，就绪后一次追赶到成熟，不把“没看到”当缺水。
#[test]
fn unready_plot_pauses_then_catches_up() {
    let open = Arc::new(AtomicBool::new(false));
    let table = CropTable::from_json(include_str!("../data/crops.json")).unwrap();
    let mut farm = FarmModule::system_with(0, table).with_site(Arc::new(Gate(open.clone())));
    let pos = Pos::new(1, 2, 3);
    farm.run(0, "plant 1,2,3 base:crop_wheat").unwrap();
    farm.advance(500_000);
    let held = farm.snapshot().plots[&pos].clone();
    assert!(matches!(held.state, PlotState::Growing { stage: 1, .. }));
    open.store(true, Ordering::Relaxed);
    farm.advance(500_001);
    assert_eq!(farm.snapshot().plots[&pos].state, PlotState::Mature);
}

#[test]
fn run_is_atomic_and_adopt_checks_the_slot() {
    let mut farm = FarmModule::system(0).unwrap();
    let pos = Pos::new(0, 0, 0);
    farm.run(10, "plant 0 base:crop_wheat").unwrap();
    let before = farm.snapshot();
    assert!(farm.run(20, "plant 0 base:crop_wheat").is_err());
    assert_eq!(farm.snapshot(), before);
    let plot = Plot::plant(0, WILD_TRAITS, 0);
    assert!(farm.adopt(pos, plot.clone(), Soil { nutrient: 5 }).is_err());
    assert!(farm.adopt_tilled(pos, Soil { nutrient: 5 }).is_err());
    let free = Pos::new(9, 9, 9);
    farm.adopt(free, plot, Soil { nutrient: 5 }).unwrap();
    assert_eq!(farm.snapshot().plots[&free].nutrient, 5);
    assert_eq!(farm.now(), 10);
}

#[test]
fn cell_views_list_beds_before_tilled_and_report_stages_and_stock() {
    let mut farm = FarmModule::system(0).unwrap();
    farm.run(0, "till 5,5,5").unwrap();
    farm.run(0, "plant 2 base:crop_wheat").unwrap();
    assert_eq!(farm.cells(), [Pos::slot(2), Pos::new(5, 5, 5)]);
    assert_eq!(farm.stages(), [(Pos::slot(2), 1)]);
    let tilled = farm.cell_at(Pos::new(5, 5, 5)).unwrap();
    assert_eq!(
        (tilled.nutrient, tilled.state, tilled.stage),
        (100, None, 0)
    );
    assert!(farm.cell_at(Pos::new(0, 0, 9)).is_none());
    farm.run(0, "wild fiber").unwrap();
    assert_eq!(farm.output("base:fiber"), 2);
    assert_eq!(farm.output("base:nothing"), 0);
}
