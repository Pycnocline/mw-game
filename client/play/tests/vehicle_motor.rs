//! 电动载具：电动机用车上电池的电开，没电不动；停在站台边两个充电口对上就充电，读档后接着充。
#![cfg(feature = "factory")]
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{bare, idle, Yard, CORE, FLOOR};
use glam::Vec3;
use mw_player::FrameInput;
use mw_space_store::SpaceKey;
use mw_world::BlockPos;
use std::path::PathBuf;

const MOTOR: [i32; 3] = [1, 0, 0];
const WIRE: [i32; 3] = [1, 1, 0];
const BATTERY: [i32; 3] = [1, 1, 1];
const PLUG: [i32; 3] = [2, 1, 0];
/// 站台离车身一格：充电口、电缆、电源。
const SHED_PLUG: [i32; 3] = [4, 1, 0];
const SHED_WIRE: [i32; 3] = [5, 1, 0];
const SHED_SOURCE: [i32; 3] = [6, 1, 0];

fn yard(name: &str) -> (PathBuf, Yard) {
    let dir = std::env::temp_dir().join(format!("mw-motor-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    bare(&mut y);
    // 跑道，够开到没电。
    for x in -4..=4 {
        for z in 20..56 {
            y.set(BlockPos::new(x, FLOOR, z), "base:stone");
            for up in 1..5 {
                y.set(BlockPos::new(x, FLOOR + up, z), "base:air");
            }
        }
    }
    for (at, name) in [
        (MOTOR, "base:vehicle_motor"),
        (WIRE, "base:cable_t1"),
        (BATTERY, "base:battery"),
        (PLUG, "base:dock_power:east"),
    ] {
        y.set(CORE.offset(at), name);
    }
    y.run(&idle(), 2);
    (dir, y)
}

/// 站台：一台一档的创造电源接着充电口。
fn station(y: &mut Yard) {
    y.set(CORE.offset(SHED_PLUG), "base:dock_power:west");
    y.set(CORE.offset(SHED_WIRE), "base:cable_t1");
    power(y, CORE.offset(SHED_SOURCE));
}

fn power(y: &mut Yard, at: BlockPos) {
    y.set(at, "base:creative_source");
    y.run(&idle(), 2);
    let factory = &mut y.game.industry().unwrap().shop.factory;
    assert_eq!(factory.set_creative_tier(at, 1), Some(1));
}

fn pouch(key: SpaceKey, d: [i32; 3]) -> BlockPos {
    mw_fleet::pocket(key, BlockPos::new(d[0], d[1], d[2]))
}

fn stored(y: &mut Yard, key: SpaceKey) -> u64 {
    let at = pouch(key, BATTERY);
    let status = y.game.industry().unwrap().storage_status(at);
    status.expect("车上的电池").stored
}

fn ahead() -> FrameInput {
    let mut input = idle();
    input.movement.forward = 1.0;
    input
}

fn brake() -> FrameInput {
    let mut input = idle();
    input.movement.jump = true;
    input
}

/// 按住前进开一会儿，返回走了多远。
fn drive(y: &mut Yard, key: SpaceKey, frames: u32) -> f64 {
    let from = y.game.vehicle_pose(key).unwrap().at;
    y.run(&ahead(), frames);
    let to = y.game.vehicle_pose(key).unwrap().at;
    (to[0] - from[0]).hypot(to[2] - from[2])
}

fn close(dir: PathBuf, y: Yard) {
    drop(y);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_motor_runs_on_the_battery_and_stops_without_it() {
    let (dir, mut y) = yard("run");
    let above = CORE.offset([WIRE[0], WIRE[1] + 1, WIRE[2]]);
    power(&mut y, above);
    y.run(&idle(), 60 * 2);
    y.set(above, "base:air");
    y.run(&idle(), 2);
    let key = y.game.launch_vehicle(CORE).expect("出发");
    y.run(&idle(), 30);
    let full = stored(&mut y, key);
    assert!((45_000..70_000).contains(&full), "出发前充了电：{full}");
    y.run(&idle(), 60);
    assert_eq!(stored(&mut y, key), full, "松着油门不用电");

    let power = |y: &Yard| y.game.vehicle_dash().expect("坐着").gauge.power;
    assert_eq!(power(&y), None, "松着油门不提示");
    let far = drive(&mut y, key, 60);
    assert_eq!(power(&y), None, "电够用不提示");
    let left = stored(&mut y, key);
    assert!(far > 2.0, "没有开动：{far}");
    let used = full - left;
    assert!((24_000..=31_000).contains(&used), "一秒用了 {used}");

    // 一直开到没电，刹住以后再按也不动。
    y.run(&ahead(), 60 * 2);
    assert_eq!(stored(&mut y, key), 0);
    y.run(&brake(), 60 * 2);
    let stuck = drive(&mut y, key, 60);
    assert!(stuck < 0.3, "没电还在走：{stuck}");
    assert_eq!(power(&y), Some(0), "按着油门没电要提示");
    close(dir, y);
}

#[test]
fn a_station_charges_a_parked_car_until_the_plug_is_gone() {
    let (dir, mut y) = yard("charge");
    station(&mut y);
    y.run(&idle(), 60);
    let key = y.game.launch_vehicle(CORE).expect("出发");
    y.run(&idle(), 60 * 2);
    assert!(y.game.vehicle_dash().expect("坐着").gauge.plugged);
    y.game.leave_vehicle();
    y.run(&idle(), 60 * 3);
    let first = stored(&mut y, key);
    assert!(first > 20_000, "没有充上：{first}");

    // 存档再打开，接着充。
    y.game.save().unwrap();
    let near = y.game.player().body.pos.as_vec3();
    let Yard { game, inv, .. } = y;
    drop(game);
    let mut y = Yard::open(&dir, Some(inv), near);
    y.run(&idle(), 60 * 2);
    let second = stored(&mut y, key);
    assert!(
        second > first + 20_000,
        "读档后没有接着充：{first} {second}"
    );

    y.set(CORE.offset(SHED_PLUG), "base:air");
    y.run(&idle(), 10);
    let third = stored(&mut y, key);
    y.run(&idle(), 60);
    assert_eq!(stored(&mut y, key), third, "充电口拆了还在充");
    y.set(CORE.offset(SHED_PLUG), "base:dock_power:west");
    y.run(&idle(), 60);
    assert!(stored(&mut y, key) > third, "装回去没有接着充");

    // 停回地上，电跟着回去。
    let core = cargo_yard::park(&mut y, key);
    y.run(&idle(), 2);
    let at = core.offset(BATTERY);
    let back = y.game.industry().unwrap().storage_status(at);
    assert!(back.expect("地上的电池").stored > third);
    close(dir, y);
}
