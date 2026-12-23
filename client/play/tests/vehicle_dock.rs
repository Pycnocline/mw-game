//! 载具的对接口：停在站台边两头整批装卸，两辆车之间也行；没对上、拆掉以后不送，总数不变。
#![cfg(feature = "factory")]
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{bare, idle, Yard, CORE, FLOOR};
use glam::Vec3;
use mw_items::ItemStack;
use mw_space_store::SpaceKey;
use mw_world::BlockPos;
use std::path::PathBuf;

/// 车上：箱子经管子送进发货口；收货口在旁边一格。
const STORE: [i32; 3] = [-2, 1, 0];
const OUT: [i32; 3] = [2, 1, 0];
const IN: [i32; 3] = [2, 1, 1];
/// 站台离车身一格，收货口下面用漏斗送进箱子。
const SHED_IN: [i32; 3] = [4, 1, 0];
const SHED_HOPPER: [i32; 3] = [4, 0, 0];
const SHED: [i32; 3] = [4, -1, 0];
const SHED_OUT: [i32; 3] = [4, 1, 1];

fn yard(name: &str) -> (PathBuf, Yard) {
    let dir = std::env::temp_dir().join(format!("mw-dock-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    bare(&mut y);
    y.set(CORE.offset(STORE), "base:chest");
    for x in -1..=1 {
        y.set(CORE.offset([x, 1, 0]), "base:pipe_t0");
    }
    y.set(CORE.offset(OUT), "base:dock_out:east");
    y.set(CORE.offset(IN), "base:dock_in:east");
    y.set(CORE.offset(SHED), "base:chest");
    y.set(CORE.offset(SHED_HOPPER), "base:hopper_floor");
    y.set(CORE.offset(SHED_IN), "base:dock_in:west");
    y.set(CORE.offset(SHED_OUT), "base:dock_out:west");
    y.run(&idle(), 2);
    (dir, y)
}

fn fill(y: &mut Yard, at: BlockPos, n: u32) {
    let item = y.item("cobble");
    let c = y.game.chest_at(at).unwrap();
    c.write()
        .unwrap()
        .set_slot(0, Some(ItemStack::new(item, n)));
}

fn count(y: &mut Yard, at: BlockPos) -> u32 {
    let item = y.item("cobble").0;
    let c = y.game.chest_at(at).expect("箱子");
    let n = c.read().unwrap().count_of(item);
    n
}

fn pouch(key: SpaceKey, d: [i32; 3]) -> BlockPos {
    mw_fleet::pocket(key, BlockPos::new(d[0], d[1], d[2]))
}

#[test]
fn a_parked_truck_unloads_and_loads_at_the_station() {
    let (dir, mut y) = yard("station");
    fill(&mut y, CORE.offset(STORE), 40);
    fill(&mut y, CORE.offset(SHED_OUT), 50);
    y.run(&idle(), 60);
    let left = count(&mut y, CORE.offset(SHED_OUT));
    assert_eq!(left, 50, "还是普通方块时不对接");

    let key = y.game.launch_vehicle(CORE).expect("出发");
    // 刚出发车身要弹一下，停稳才对得上。
    y.run(&idle(), 60 * 2);
    let gauge = y.game.vehicle_dash().expect("坐着").gauge;
    assert!(gauge.loads && gauge.unloads && !gauge.plugged, "{gauge:?}");
    y.game.leave_vehicle();
    y.run(&idle(), 60 * 4);
    assert_eq!(count(&mut y, pouch(key, IN)), 50, "没有装上车");
    assert_eq!(count(&mut y, CORE.offset(SHED_OUT)), 0);
    y.run(&idle(), 60 * 26);
    assert_eq!(count(&mut y, CORE.offset(SHED)), 40, "没有卸进箱子");
    assert_eq!(count(&mut y, pouch(key, STORE)), 0);

    // 站台的口拆了就不再送，车上的货留着。
    y.set(CORE.offset(SHED_IN), "base:air");
    y.run(&idle(), 2);
    fill(&mut y, pouch(key, OUT), 30);
    y.run(&idle(), 60);
    assert_eq!(count(&mut y, pouch(key, OUT)), 30);
    // 装回去接着送，和帧率无关：一个周期一批，每批十六件。
    y.set(CORE.offset(SHED_IN), "base:dock_in:west");
    y.run(&idle(), 60);
    assert_eq!(count(&mut y, pouch(key, OUT)), 0);
    drop(y);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn docks_survive_a_reload() {
    let (dir, mut y) = yard("reload");
    let key = y.game.launch_vehicle(CORE).expect("出发");
    y.game.leave_vehicle();
    y.run(&idle(), 60 * 2);
    y.game.save().unwrap();
    let near = y.game.player().body.pos;
    let Yard { game, inv, .. } = y;
    drop(game);
    let mut y = Yard::open(&dir, Some(inv), near.as_vec3());
    fill(&mut y, CORE.offset(SHED_OUT), 50);
    y.run(&idle(), 60 * 3);
    assert_eq!(count(&mut y, pouch(key, IN)), 50);
    drop(y);
    let _ = std::fs::remove_dir_all(dir);
}
