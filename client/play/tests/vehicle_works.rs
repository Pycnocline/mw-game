//! 载具上的机器和电网：内容跟着走，车上照常发电和加工，存档、停车、挖掉、摔碎都不丢不多。
#![cfg(feature = "factory")]
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{idle, Yard, CORE, FLOOR};
use glam::Vec3;
use mw_items::ItemId;
use mw_world::BlockPos;
use std::path::PathBuf;

const GENERATOR: [i32; 3] = [1, 1, 1];
const WIRE: [i32; 3] = [0, 1, 1];
const CRUSHER: [i32; 3] = [-1, 1, 1];
const BATTERY: [i32; 3] = [0, 1, 2];
/// 粉碎一份要两秒。
const COAL: u32 = 12;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-works-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn yard(name: &str) -> (PathBuf, Yard) {
    let dir = folder(name);
    let y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    (dir, y)
}

/// 原来的车再加一套发电机、电线、电池和粉碎机。
fn equip(y: &mut Yard) {
    y.build();
    for (at, name) in [
        (GENERATOR, "base:generator"),
        (WIRE, "base:cable_t1"),
        (BATTERY, "base:battery"),
        (CRUSHER, "base:crusher"),
    ] {
        y.set(CORE.offset(at), name);
    }
    y.run(&idle(), 2);
}

/// 电池只收不花燃料的电：临时接一台创造电源充一会儿。
fn charge(y: &mut Yard) {
    let above = CORE.offset([WIRE[0], WIRE[1] + 1, WIRE[2]]);
    y.set(above, "base:creative_source");
    y.run(&idle(), 2);
    let factory = &mut y.game.industry().unwrap().shop.factory;
    assert_eq!(factory.set_creative_tier(above, 1), Some(1));
    y.run(&idle(), 120);
    y.set(above, "base:air");
    y.run(&idle(), 2);
}

fn feed(y: &mut Yard, at: BlockPos, item: ItemId, n: u32) {
    let shop = y.game.industry().unwrap();
    assert_eq!(
        shop.with_machine(at, |unit| unit.input.insert(item.0, n)),
        Some(n)
    );
}

/// 粉碎机里还剩的料、在做的料和做好的粉。
fn held(y: &mut Yard, at: BlockPos) -> Option<(u32, u32)> {
    let (coal, dust) = (y.item("coal").0, y.item("powder_coal").0);
    y.game.industry().unwrap().read_machine(at, |unit| {
        let doing = unit.capture().batches.into_iter().flat_map(|b| b.inputs);
        let doing: u32 = doing.filter(|i| i.0 == coal).map(|i| i.1).sum();
        (unit.input.count(coal) + doing, unit.output.count(dust))
    })
}

fn fuel(y: &mut Yard, at: BlockPos) -> Option<u64> {
    Some(y.game.industry()?.generator_status(at)?.fuel)
}

fn stored(y: &mut Yard, at: BlockPos) -> Option<u64> {
    Some(y.game.industry()?.storage_status(at)?.stored)
}

fn close(dir: PathBuf, y: Yard) {
    drop(y);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn machines_ride_run_save_and_come_back() {
    let (dir, mut y) = yard("ride");
    equip(&mut y);
    let coal = y.item("coal");
    let ground = |at| CORE.offset(at);
    assert!(
        y.game
            .industry()
            .unwrap()
            .add_fuel(ground(GENERATOR), "coal", 4)
            > 0
    );
    charge(&mut y);
    feed(&mut y, ground(CRUSHER), coal, COAL);
    y.run(&idle(), 30);
    let (left, made) = held(&mut y, ground(CRUSHER)).unwrap();
    assert_eq!(left + made, COAL);
    let (fire, charge) = (
        fuel(&mut y, ground(GENERATOR)).unwrap(),
        stored(&mut y, ground(BATTERY)).unwrap(),
    );
    assert!(fire > 0 && charge > 0, "出发前在发电：{fire} {charge}");

    let key = y.game.launch_vehicle(CORE).expect("带着机器也能出发");
    y.run(&idle(), 1);
    y.game.leave_vehicle();
    assert!(y.game.loose_items().next().is_none(), "出发时没有掉东西");
    assert_eq!(held(&mut y, ground(CRUSHER)), None, "地上那台已经没了");
    y.hover(key);
    let at = y.use_cell(key, CRUSHER).opened.expect("车上能打开机器窗口");
    let (l, m) = held(&mut y, at).unwrap();
    assert_eq!(l + m, COAL);
    let power = y.use_cell(key, GENERATOR).opened.expect("发电机窗口");
    let cell = y.use_cell(key, BATTERY).opened.expect("电池窗口");
    let (f, c) = (fuel(&mut y, power).unwrap(), stored(&mut y, cell).unwrap());
    assert!(f <= fire && f + 20_000 > fire, "燃料跟着走：{fire} -> {f}");
    assert!(c + 20_000 > charge, "电量跟着走：{charge} -> {c}");

    // 车上照常加工。
    y.run(&idle(), 60 * 4);
    let (_, more) = held(&mut y, at).unwrap();
    assert!(more > m, "在车上接着粉碎：{m} -> {more}");

    y.game.save().unwrap();
    let before = (held(&mut y, at), fuel(&mut y, power), stored(&mut y, cell));
    let near = y.game.player().body.pos;
    let Yard { game, inv, .. } = y;
    drop(game);
    let mut y = Yard::open(&dir, Some(inv), near.as_vec3());
    let (l, m) = held(&mut y, at).expect("读档后机器还在车上");
    assert_eq!(l + m, COAL);
    assert!(m >= before.0.unwrap().1);
    assert!(fuel(&mut y, power).unwrap() <= before.1.unwrap());
    y.run(&idle(), 60);

    let core = y.game.park_vehicle(key).unwrap();
    y.run(&idle(), 5);
    let home = core.offset(CRUSHER);
    let (l, m) = held(&mut y, home).expect("机器回到地上");
    assert_eq!(l + m, COAL);
    assert_eq!(held(&mut y, at), None, "车上那份已经搬走");
    y.run(&idle(), 60 * 30);
    assert_eq!(held(&mut y, home), Some((0, COAL)), "停下以后做完了");
    assert!(y.game.loose_items().next().is_none());
    close(dir, y);
}

/// 背包、地上、粉碎机里还没做的煤，连同做好的粉，一共多少。
fn everywhere(y: &mut Yard) -> u32 {
    let (coal, dust) = (y.item("coal"), y.item("powder_coal"));
    let mut sum = 0;
    for item in [coal, dust] {
        sum += y.inv.inv.count(item) + y.loose(item);
    }
    for x in -20..20 {
        for z in -20..20 {
            for h in 1..12 {
                let at = BlockPos::new(x, FLOOR + h, z);
                sum += held(y, at).map_or(0, |(l, m)| l + m);
            }
        }
    }
    sum
}

#[test]
fn a_machine_dug_aboard_gives_everything_once() {
    let (dir, mut y) = yard("dig");
    equip(&mut y);
    let coal = y.item("coal");
    feed(&mut y, CORE.offset(CRUSHER), coal, COAL);
    let key = y.game.launch_vehicle(CORE).unwrap();
    y.run(&idle(), 60);
    y.game.leave_vehicle();
    y.fly(false);
    y.run(&idle(), 60);
    assert_eq!(y.game.on_space().map(|s| s.0), Some(key), "站在甲板上");
    y.dig(key, CRUSHER);
    y.run(&idle(), 5);
    assert_eq!(everywhere(&mut y), COAL, "一件不多一件不少");
    close(dir, y);
}

#[test]
fn a_machine_cut_off_the_vehicle_keeps_its_contents() {
    let (dir, mut y) = yard("cut");
    equip(&mut y);
    for x in [3, 4] {
        y.set(CORE.offset([x, 0, 0]), "base:planks");
    }
    let far = CORE.offset([4, 1, 0]);
    y.set(far, "base:crusher");
    y.run(&idle(), 2);
    let coal = y.item("coal");
    feed(&mut y, far, coal, COAL);
    let key = y.game.launch_vehicle(CORE).unwrap();
    y.run(&idle(), 60);
    y.game.leave_vehicle();
    y.fly(false);
    y.run(&idle(), 60);
    y.dig(key, [3, 0, 0]);
    y.run(&idle(), 600);
    assert_eq!(y.game.vehicles(), [key], "断下来的部分已经落地");
    assert_eq!(y.loose(coal), 0, "机器完整地落在地上");
    assert_eq!(everywhere(&mut y), COAL);
    close(dir, y);
}

#[test]
fn a_crashed_machine_spills_exactly_what_it_held() {
    let (dir, mut y) = yard("crash");
    y.build();
    let top = BlockPos::new(-10, FLOOR + 24, 0);
    let up = Vec3::new(0.5, FLOOR as f32 + 16.0, 0.5);
    y.game.player_mut().teleport(up);
    for _ in 0..300 {
        y.run(&idle(), 1);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let below = top.offset([0, -1, 0]);
    y.set(top, "base:vehicle_core");
    y.set(below, "base:crusher");
    y.set(top.offset([0, 1, 0]), "base:vehicle_engine");
    y.run(&idle(), 2);
    let coal = y.item("coal");
    feed(&mut y, below, coal, COAL);
    y.game.launch_vehicle(top).unwrap();
    y.game.leave_vehicle();
    y.game.player_mut().teleport(up);
    y.run(&idle(), 600);
    assert_eq!(y.loose(coal), COAL, "撞碎的机器把东西撒出来");
    close(dir, y);
}
