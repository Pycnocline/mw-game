//! 干式贮存场端到端：收棒、发电、减半、到点交货，读档接着走。预期值手算。
//!
//! 一件组件 9 根：前 8,000 秒每秒 2 单位，后 8,000 秒每秒 1 单位，然后变成 9 根陈化燃料棒。

mod grand_kit;

use grand_kit::{at, Site, POOL};
use mw_mod_powerplant::{PlantStatus, Stall};
use mw_mod_structure::Facing;

const ID: &str = "base:dry_store";
const COOLED: [i32; 3] = [-4, 0, 0];
const AGED: [i32; 3] = [4, 0, 0];
const POWER: [[i32; 3]; 2] = [[-2, 0, 8], [2, 0, 8]];

fn store() -> Site {
    let mut s = Site::open();
    s.build(ID, "dry_store_controller_t6", POOL, Facing::North);
    s.put(at(COOLED), "port_item_in");
    s.put(at(AGED), "port_item_out");
    for d in POWER {
        s.put(at(d), "port_energy_t3");
    }
    s.flush();
    s.wake(1);
    s
}

fn insert(s: &mut Site, n: u32) {
    let id = s.item("fission_rod_cooled");
    assert_eq!(s.machine(COOLED, |m| m.input.insert(id, n)), n);
}

fn aged(s: &mut Site) -> u32 {
    let id = s.item("fission_rod_aged");
    s.machine(AGED, |m| m.output.count(id))
}

/// 两个能量口现在一共能发多少，单位/秒。
fn output(s: &Site) -> u64 {
    let grid = s.state.industry.shop.factory.plant.grid();
    (0..grid.spec().sources.len())
        .map(|i| grid.free_output(i))
        .sum()
}

#[test]
fn three_assemblies_halve_and_then_come_out_aged() {
    let mut s = store();
    let why = |s: &Site| s.state.powerplants.status(POOL).unwrap();
    assert_eq!(why(&s), PlantStatus::Idle(Some(Stall::NoFuel)));
    insert(&mut s, 29);
    s.run(1_000, 10_000);
    // 29 根凑成三件，余 2 根留在入口。两个口分 6 单位。
    let cooled = s.item("fission_rod_cooled");
    assert_eq!(s.machine(COOLED, |m| m.input.count(cooled)), 2);
    assert_eq!((output(&s), why(&s)), (6, PlantStatus::Running));
    // 第一拍（0.1 秒）开头入库，所以 8,000 秒时已减半。
    s.run(10_000, 7_990_000);
    assert_eq!((output(&s), aged(&mut s)), (3, 0));
    s.run(10_000, 8_010_000);
    assert_eq!((output(&s), aged(&mut s)), (0, 27));
}

#[test]
fn a_store_without_an_outlet_does_not_start() {
    let mut s = Site::open();
    s.build(ID, "dry_store_controller_t6", POOL, Facing::North);
    s.put(at(COOLED), "port_item_in");
    s.put(at(POWER[0]), "port_energy_t3");
    s.flush();
    assert_eq!(s.state.powerplants.count(), 0);
    s.put(at(AGED), "port_item_out");
    s.flush();
    assert_eq!(s.state.powerplants.count(), 1);
}
