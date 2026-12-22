//! 在车上挖放、车轮的画面姿态、停车时方块的朝向。
mod common;

use common::{Yard, CAR, FLOOR};
use mw_fleet::{Controls, Heading};
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};

fn go(throttle: f32) -> Controls {
    Controls {
        throttle,
        brake: false,
        manned: true,
        ..Controls::default()
    }
}

#[test]
fn digging_aboard_changes_the_weight_and_can_cut_the_car() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    // 车后面拖一根三格长的木梁。
    let planks = y.id("base:planks");
    for z in 3..6 {
        y.set(core.offset([0, 0, z]), planks);
    }
    let key = y.launch(core, Heading::North).unwrap();
    y.run(1.0);
    let mass = |y: &Yard| y.fleet.status(key).unwrap().mass;
    let before = mass(&y);
    let at = BlockPos::new(0, 1, 0);
    y.spaces.get_mut(key).unwrap().set(at, planks);
    y.fleet
        .edited(&mut y.spaces, &y.catalog, key, at)
        .expect("能放");
    assert!(mass(&y) > before);
    assert_eq!(y.fleet.bounds(key).unwrap().1[1], 1);
    // 挖断木梁，后面两格成为没有核心的另一辆。
    let at = BlockPos::new(0, 0, 3);
    y.spaces.get_mut(key).unwrap().set(at, AIR);
    let out = y
        .fleet
        .edited(&mut y.spaces, &y.catalog, key, at)
        .expect("能挖");
    let (_, rest) = out.split[0];
    assert_eq!(y.spaces.get(rest).unwrap().cells().len(), 2);
    assert!(y.fleet.core(rest).is_none() && y.fleet.core(key).is_some());
}

#[test]
fn wheels_sit_on_the_ground_and_roll() {
    for heading in [Heading::North, Heading::East, Heading::West] {
        let mut y = Yard::new();
        let core = y.car(CAR);
        let key = y.launch(core, heading).unwrap();
        y.fleet.control(key, go(1.0));
        y.run(2.0);
        let car = y.fleet.pose(key).unwrap();
        let wheels = y.fleet.moving(key);
        assert_eq!(wheels.len(), 4);
        for w in wheels {
            let at = car.carry(&w.pose);
            let foot = at.at[1] - f64::from(y.fleet.wheel_radius());
            assert!((foot - f64::from(FLOOR + 1)).abs() < 0.15, "{foot}");
            assert!(w.roll > 1.0);
            // 轮心在自己那一格的正中下方。
            let p = w.pose.at;
            assert!((p[0] - f64::from(w.cell.x) - 0.5).abs() < 1e-6);
            assert!((p[2] - f64::from(w.cell.z) - 0.5).abs() < 1e-6);
        }
    }
}

#[test]
fn facing_blocks_turn_with_the_car() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let first = y.id("base:stairs");
    let north = y.registry.variant(first, 0).unwrap();
    // 车头左前方放一格朝前的楼梯，然后向右拐大约一个直角停下。
    y.set(core.offset([0, 1, -2]), north);
    let key = y.launch(core, Heading::North).unwrap();
    y.run(0.5);
    let ahead = |y: &Yard| y.fleet.pose(key).unwrap().way_out([0.0, 0.0, -1.0]);
    y.fleet.control(
        key,
        Controls {
            steer: 1.0,
            ..go(0.5)
        },
    );
    while ahead(&y)[0] < 0.95 {
        y.run(0.1);
        assert!(y.ms < 40_000, "没拐过来");
    }
    y.fleet.control(key, Controls::default());
    y.run(4.0);
    let at = y.park(key).unwrap();
    let found = |d: [i32; 3]| {
        let p = at.offset(d);
        y.block(p.x, p.y, p.z)
    };
    // 原来在车头方向，现在在 +x 方向，朝向也从北变成东。
    assert_eq!(found([2, 1, 0]), BlockId(first.0 + 1));
}
