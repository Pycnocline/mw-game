//! 乏燃料水池端到端：收棒、耗水、到点交货、断水停表。预期值手算。
//!
//! - 一件组件 9 根，泡 8,000 秒，每秒耗水 10 毫升；
//! - 两件一起泡，每秒 20 毫升。

mod grand_kit;

use grand_kit::{at, Site, POOL};
use mw_mod_structure::Facing;

const ID: &str = "base:fuel_basin";
const HOT: [i32; 3] = [-6, 0, 5];
const COOLED: [i32; 3] = [6, 0, 5];
const WATER: [i32; 3] = [-2, 0, 10];

fn basin() -> Site {
    let mut s = Site::open();
    s.build(ID, "fuel_basin_controller_t6", POOL, Facing::North);
    s.put(at(HOT), "port_item_in");
    s.put(at(COOLED), "port_item_out");
    s.put(at(WATER), "port_fluid_in_t7");
    s.flush();
    s.wake(1);
    s
}

fn insert(s: &mut Site, n: u32) {
    let spent = s.item("fission_rod_spent");
    assert_eq!(s.machine(HOT, |m| m.input.insert(spent, n)), n);
}

fn cooled(s: &mut Site) -> u32 {
    let id = s.item("fission_rod_cooled");
    s.machine(COOLED, |m| m.output.count(id))
}

#[test]
fn two_assemblies_drink_twenty_millilitres_a_second() {
    let mut s = basin();
    insert(&mut s, 20);
    s.fill(WATER, "water", 1_000);
    s.run(50, 10_000);
    // 20 根凑成两件，余 2 根留在入口。10 秒耗 200 毫升。
    let spent = s.item("fission_rod_spent");
    assert_eq!(s.machine(HOT, |m| m.input.count(spent)), 2);
    assert_eq!(s.tanks(&[WATER]), 800);
    assert_eq!(cooled(&mut s), 0);
}

#[test]
fn rods_come_out_after_8000_seconds_of_water() {
    let mut s = basin();
    insert(&mut s, 9);
    // 水只够 100 秒：停表，既不坏也不丢进度。
    s.fill(WATER, "water", 1_000);
    s.run(1_000, 500_000);
    assert_eq!((s.tanks(&[WATER]), cooled(&mut s)), (0, 0));
    // 还差 7,900 秒的水。每 50 秒补 500 毫升，补 158 次。
    for _ in 0..157 {
        s.fill(WATER, "water", 500);
        s.run(1_000, 50_000);
    }
    assert_eq!(cooled(&mut s), 0);
    s.fill(WATER, "water", 500);
    s.run(1_000, 51_000);
    assert_eq!((s.tanks(&[WATER]), cooled(&mut s)), (0, 9));
}
