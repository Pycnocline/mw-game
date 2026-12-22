//! 出发、行驶、停车、冻结和存档，都在一块平地上做。
mod common;

use common::{Yard, CAR, FLOOR};
use mw_fleet::{Controls, Heading, Spaces, Stop, Stuck};
use mw_world::{BlockPos, ChunkPos, AIR};

fn go(throttle: f32) -> Controls {
    Controls {
        throttle,
        brake: false,
        manned: true,
        ..Controls::default()
    }
}

#[test]
fn launch_takes_the_car_and_leaves_the_ground() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let before = y.count();
    let key = y.launch(core, Heading::North).unwrap();
    assert_eq!(y.spaces.get(key).unwrap().cells().len(), before);
    assert_eq!(y.count(), 0, "车不该留在世界里");
    assert_eq!(y.block(CAR.x, FLOOR, CAR.z), y.id("base:grass"));
    // 出发那一刻，画面上的位置和原来分毫不差。
    let p = y.fleet.shown(key).unwrap().point_out([0.0; 3]);
    assert_eq!(p, [core.x, core.y, core.z].map(f64::from));
}

#[test]
fn drives_toward_the_heading() {
    for (heading, way) in [
        (Heading::North, [0.0, -1.0]),
        (Heading::East, [1.0, 0.0]),
        (Heading::South, [0.0, 1.0]),
        (Heading::West, [-1.0, 0.0]),
    ] {
        let mut y = Yard::new();
        let core = y.car(CAR);
        let key = y.launch(core, heading).unwrap();
        y.run(1.0);
        y.fleet.control(key, go(1.0));
        y.run(2.0);
        let p = y.fleet.pose(key).unwrap().at;
        let d = [p[0] - f64::from(core.x), p[2] - f64::from(core.z)];
        let along = d[0] * way[0] + d[1] * way[1];
        let aside = d[0] * way[1] - d[1] * way[0];
        assert!(along > 5.0 && aside.abs() < 1.0, "{heading:?} {d:?}");
    }
}

#[test]
fn parks_back_into_the_world() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let count = y.count();
    let key = y.launch(core, Heading::North).unwrap();
    y.fleet.control(key, go(1.0));
    y.run(2.0);
    assert_eq!(y.park(key), Err(Stuck::Moving));
    y.fleet.control(key, Controls::default());
    y.run(4.0);
    let at = y.park(key).unwrap();
    assert!(at.z < core.z - 5);
    assert_eq!(y.block(at.x, at.y, at.z), y.id("base:vehicle_core"));
    assert_eq!(y.count(), count, "一格都不能少");
    assert!(y.fleet.is_empty() && y.spaces.iter().next().is_none());
    // 放下以后还能再出发。
    y.launch(at, Heading::South).unwrap();
}

#[test]
fn turned_car_parks_square() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let count = y.count();
    let key = y.launch(core, Heading::North).unwrap();
    let turn = Controls {
        steer: 1.0,
        ..go(0.6)
    };
    y.run(0.5);
    y.fleet.control(key, turn);
    y.run(2.5);
    y.fleet.control(key, Controls::default());
    y.run(4.0);
    y.park(key).unwrap();
    assert_eq!(y.count(), count);
}

#[test]
fn full_space_keeps_the_car() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    y.run(2.0);
    // 把周围填实，车仍在自己的空间里。
    let stone = y.id("base:stone");
    for x in -8..9 {
        for dy in 1..9 {
            for z in -8..9 {
                y.set(BlockPos::new(CAR.x + x, FLOOR + dy, CAR.z + z), stone);
            }
        }
    }
    let cells = y.spaces.get(key).unwrap().cells();
    assert_eq!(y.park(key), Err(Stuck::NoRoom));
    assert_eq!(y.spaces.get(key).unwrap().cells(), cells);
    assert_eq!(y.spaces.iter().count(), 1);
}

#[test]
fn refuses_what_it_cannot_carry() {
    let mut y = Yard::new();
    assert_eq!(y.launch(CAR, Heading::North), Err(Stop::NoCore));
    let core = y.car(CAR);
    let count = y.count();
    let chest = core.offset([0, 1, 0]);
    y.set(chest, y.id("base:chest"));
    assert_eq!(y.launch(core, Heading::North), Err(Stop::Holds(chest)));
    y.set(chest, AIR);
    assert_eq!(y.count(), count);
    // 连着一大片木板地面，太大。
    let planks = y.id("base:planks");
    for x in 0..80 {
        for z in 0..60 {
            y.set(BlockPos::new(x - 30, core.y + 3, z - 30), planks);
        }
    }
    y.set(core.offset([0, 1, 0]), planks);
    y.set(core.offset([0, 2, 0]), planks);
    assert_eq!(y.launch(core, Heading::North), Err(Stop::TooMany));
}

#[test]
fn freezes_while_chunks_are_missing() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    y.fleet.control(key, go(1.0));
    y.run(1.0);
    let at = BlockPos::new(CAR.x, FLOOR, CAR.z).chunk();
    let saved = y.world.remove_chunk(at).unwrap();
    y.run(0.1);
    let held = y.fleet.pose(key).unwrap();
    assert!(y.fleet.status(key).is_none(), "应该冻结");
    y.run(3.0);
    assert_eq!(y.fleet.pose(key).unwrap(), held);
    y.world.insert_chunk(at, saved);
    y.run(0.1);
    assert!(y.fleet.status(key).is_some(), "应该醒来");
    let now = y.fleet.pose(key).unwrap();
    assert!((now.at[1] - held.at[1]).abs() < 0.2);
    // 速度接着原来的走。
    assert!(now.velocity[2] < -1.0, "{:?}", now.velocity);
}

#[test]
fn save_and_load_keep_everything() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::East).unwrap();
    y.fleet.control(key, go(1.0));
    y.run(1.5);
    y.fleet.write_notes(&mut y.spaces);
    let mut store = common::Shelf::default();
    let mut ledger = Default::default();
    y.spaces.save(&mut store, &mut ledger, &y.registry).unwrap();
    let (pose, cells) = (
        y.fleet.pose(key).unwrap(),
        y.spaces.get(key).unwrap().cells(),
    );

    let (spaces, _, missing) = Spaces::load(&mut store, &y.registry).unwrap();
    assert!(missing.is_empty());
    y.spaces = spaces;
    y.fleet = common::fleet();
    assert!(y.fleet.restore(&y.spaces, &y.catalog).is_empty());
    assert_eq!(y.fleet.pose(key).unwrap(), pose);
    assert_eq!(y.fleet.heading(key), Some(Heading::East));
    assert_eq!(y.fleet.core(key), Some(BlockPos::new(0, 0, 0)));
    assert_eq!(y.spaces.get(key).unwrap().cells(), cells);
    y.run(0.2);
    assert!(y.fleet.status(key).is_some());
}

#[test]
fn crash_drops_blocks_and_nothing_is_lost() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    // 车头前面挑出一截玻璃，撞墙先碎。
    let glass = y.id("base:glass");
    for i in 0..3 {
        y.set(core.offset([0, 0, -3 - i]), glass);
    }
    let stone = y.id("base:stone");
    for x in -10..11 {
        for dy in 1..7 {
            y.set(BlockPos::new(CAR.x + x, FLOOR + dy, CAR.z - 40), stone);
        }
    }
    let count = y.count();
    let key = y.launch(core, Heading::North).unwrap();
    y.fleet.control(key, go(1.0));
    let mut lost = 0;
    for _ in 0..80 {
        lost += y.run(0.1).lost.len();
    }
    assert!(lost > 0, "这么快撞墙应该碎点什么");
    lost += y.wrecks();
    let left: usize = y.spaces.iter().map(|(_, s)| s.cells().len()).sum();
    assert_eq!(left + lost + y.count(), count);
}

#[test]
fn unloaded_edge_stops_launch() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let far = ChunkPos::new(core.chunk().x, core.chunk().y + 1, core.chunk().z);
    y.world.remove_chunk(far);
    let top = far.origin().y;
    let planks = y.id("base:planks");
    for h in core.y + 1..top {
        y.set(BlockPos::new(core.x, h, core.z), planks);
    }
    let edge = BlockPos::new(core.x, top, core.z);
    assert_eq!(y.launch(core, Heading::North), Err(Stop::Unloaded(edge)));
}

#[test]
fn hull_floats_on_a_lake_with_air_below() {
    let mut y = Yard::new();
    // 挖一个六格深的池子，水面和地面齐平，池底下面还有空洞。
    let water = y.id("base:water");
    for x in -14..15 {
        for z in -14..15 {
            for d in 0..6 {
                y.set(BlockPos::new(CAR.x + x, FLOOR - d, CAR.z + z), water);
            }
            y.set(BlockPos::new(CAR.x + x, FLOOR - 8, CAR.z + z), AIR);
        }
    }
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    y.run(8.0);
    let h = y.fleet.pose(key).unwrap().at[1];
    let top = f64::from(FLOOR) + 1.0;
    assert!(
        (top - 1.5..top).contains(&h),
        "应该半浮在水面，核心高度 {h}"
    );
}

#[test]
fn broken_off_arm_returns_to_the_world() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    // 两边各用两格玻璃挑着一块木板，路边的石柱正好撞在右边的玻璃上。
    let (glass, planks) = (y.id("base:glass"), y.id("base:planks"));
    for side in [-1, 1] {
        for x in [3, 4] {
            y.set(core.offset([side * x, 0, 0]), glass);
        }
        for z in -1..2 {
            y.set(core.offset([side * 5, 0, z]), planks);
        }
    }
    let stone = y.id("base:stone");
    for h in 1..7 {
        y.set(BlockPos::new(CAR.x + 4, FLOOR + h, CAR.z - 30), stone);
    }
    let count = y.count();
    let key = y.launch(core, Heading::North).unwrap();
    y.fleet.control(key, go(1.0));
    let mut all = y.run(3.5);
    y.fleet.control(key, Controls::default());
    let rest = y.run(10.0);
    all.lost.extend(rest.lost);
    all.split.extend(rest.split);
    assert!(!all.split.is_empty(), "接头是玻璃，应该断开");
    for (_, piece) in &all.split {
        assert_eq!(y.fleet.core(*piece), None);
    }
    let lost = all.lost.len() + y.wrecks();
    let left: usize = y.spaces.iter().map(|(_, s)| s.cells().len()).sum();
    assert_eq!(left + lost + y.count(), count);
    assert_eq!(y.fleet.keys().count(), 1, "残骸应该已经放回世界");
}
