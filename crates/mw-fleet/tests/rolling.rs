//! 车轮贴地：直开时不断装入新地形也不悬空，驮着又高又重的东西也停得稳。
mod common;
use common::{Yard, CAR};
use mw_fleet::{Controls, Heading};

#[test]
fn wheels_keep_their_grip_while_new_ground_loads_ahead() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let car = y.launch(core, Heading::North).unwrap();
    y.run(1.0);
    let go = Controls {
        throttle: 0.9,
        steer: 0.0,
        lift: 0.0,
        brake: false,
        manned: true,
    };
    y.fleet.control(car, go);
    let from = y.fleet.pose(car).unwrap().at[2];
    let mut sink = 0.0;
    for step in 0..190 {
        y.run(0.02);
        let now = y.fleet.pose(car).unwrap().velocity[1];
        // 悬空一步就会按重力往下掉，一下少 0.33 格/秒。
        assert!(now - sink > -0.15, "第 {step} 步往下掉了：{sink} 到 {now}");
        sink = now;
    }
    let gone = from - y.fleet.pose(car).unwrap().at[2];
    assert!(gone > 48.0, "要开过好几块地形：{gone}");
}

/// 甲板上摞一座又高又重的铁塔，开一小段再刹住，要停稳，不能在原地一直抖。
#[test]
fn a_tall_heavy_load_settles_instead_of_shaking() {
    for (high, half) in [(2, 1), (7, 1), (5, 2), (12, 2)] {
        let mut y = Yard::new();
        let core = y.car(CAR);
        let iron = y.id("base:iron_block");
        for h in 1..=high {
            for x in -half..=half {
                for z in -half..=half {
                    y.set(core.offset([x, h, z]), iron);
                }
            }
        }
        let car = y.launch(core, Heading::North).unwrap();
        let go = Controls {
            throttle: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        };
        y.fleet.control(car, go);
        y.run(0.5);
        y.fleet.control(car, Controls::default());
        y.run(8.0);
        let from = y.fleet.pose(car).unwrap();
        let mut worst = 0.0f64;
        for _ in 0..120 {
            y.run(1.0 / 60.0);
            let p = y.fleet.pose(car).unwrap();
            let size = |v: [f64; 3]| v.iter().map(|v| v * v).sum::<f64>().sqrt();
            worst = worst.max(size(p.velocity)).max(size(p.spin));
        }
        let to = y.fleet.pose(car).unwrap();
        let crept = (0..3)
            .map(|i| (to.at[i] - from.at[i]).abs())
            .fold(0.0, f64::max);
        println!("{high} 层，半宽 {half}：最快 {worst:.3}，挪了 {crept:.4}");
        assert!(worst < 0.1, "{high} 层还在抖：{worst}");
        assert!(crept < 0.02, "{high} 层自己在挪：{crept}");
        y.park(car).unwrap();
    }
}
