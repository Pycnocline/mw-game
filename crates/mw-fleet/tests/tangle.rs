//! 撞在一起以后：车轮不容易掉，没人开也会落回地上，两辆不会互相穿进去。
mod common;
use common::{Yard, FLOOR};
use mw_fleet::{Controls, Heading, SpaceKey};
use mw_world::{BlockPos, AIR};

const HOME: BlockPos = BlockPos::new(0, FLOOR + 1, -10);

/// 按图纸用方块搭一辆，返回驾驶座的位置。
fn build(y: &mut Yard, kind: &str, at: BlockPos) -> BlockPos {
    let plan = mw_vehicle_plan::plan(kind).unwrap();
    let c = plan.core();
    let core = at.offset([0, c[1], 0]);
    for (p, name) in plan.cells() {
        let id = y.id(name);
        y.set(core.offset([p[0] - c[0], p[1] - c[1], p[2] - c[2]]), id);
    }
    core
}

fn full(steer: f32) -> Controls {
    Controls {
        throttle: 1.0,
        steer,
        brake: false,
        manned: true,
        ..Controls::default()
    }
}

/// 歪了多少度。
fn tilt(y: &Yard, key: SpaceKey) -> f64 {
    let up = y.fleet.pose(key).unwrap().way_out([0.0, 1.0, 0.0])[1];
    up.clamp(-1.0, 1.0).acos().to_degrees()
}

/// `key` 有几格的正中落在 `other` 的方块里。
fn inside(y: &Yard, key: SpaceKey, other: SpaceKey) -> usize {
    let (p, q) = (y.fleet.pose(key).unwrap(), y.fleet.pose(other).unwrap());
    let theirs = y.spaces.get(other).unwrap();
    let cells = y.spaces.get(key).unwrap().cells();
    let hit = |c: &BlockPos| {
        let mid = p.point_out([c.x, c.y, c.z].map(|v| f64::from(v) + 0.5));
        let [x, h, z] = q.point_in(mid).map(|v| v.floor() as i32);
        theirs.get(BlockPos::new(x, h, z)) != AIR
    };
    cells.iter().filter(|(c, _)| hit(c)).count()
}

fn wheels(y: &Yard, key: SpaceKey) -> usize {
    let wheel = y.id("base:vehicle_wheel");
    let cells = y.spaces.get(key).unwrap().cells();
    cells.iter().filter(|(_, b)| *b == wheel).count()
}

#[test]
fn a_car_that_rams_a_plane_keeps_its_wheels_and_settles() {
    let (mut kept, mut flat, mut runs) = (0, 0, 0);
    for aim in (-12..=12).step_by(3) {
        for steer in [-0.3, 0.0, 0.3] {
            let mut y = Yard::new();
            let plane = build(&mut y, "plane", HOME);
            let core = build(&mut y, "car", BlockPos::new(aim, FLOOR + 1, 16));
            let car = y.launch(core, Heading::North).unwrap();
            y.run(1.0);
            for part in [0.0, steer, 0.0] {
                y.fleet.control(car, full(part));
                y.run(1.5);
            }
            y.fleet.control(car, Controls::default());
            y.run(6.0);
            // 被撞过的飞机接着开走。
            let Ok(plane) = y.launch(plane, Heading::North) else {
                continue;
            };
            y.run(4.0);
            assert_eq!(inside(&y, car, plane) + inside(&y, plane, car), 0, "{aim}");
            y.fleet.control(plane, full(0.0));
            y.run(5.0);
            y.fleet.control(plane, Controls::default());
            y.run(8.0);
            runs += 1;
            kept += usize::from(wheels(&y, car) == 4);
            flat += usize::from(tilt(&y, car) < 6.0);
        }
    }
    assert!(runs >= 20, "{runs}");
    assert!(kept * 10 >= runs * 9, "{runs} 次里 {kept} 次四个轮子都在");
    assert!(flat * 10 >= runs * 9, "{runs} 次里 {flat} 次停平了");
}

#[test]
fn an_unmanned_car_falls_when_its_support_goes() {
    let mut y = Yard::new();
    // 车头架在木台上，翘着停稳。
    let planks = y.id("base:planks");
    let core = build(&mut y, "car", BlockPos::new(0, FLOOR + 4, 0));
    let stand: Vec<_> = (-4..=4)
        .flat_map(|x| (-6..=6).flat_map(move |z| (1..=3).map(move |h| (x, h, z))))
        .collect();
    let car = y.launch(core, Heading::North).unwrap();
    for &(x, h, z) in &stand {
        y.set(BlockPos::new(x, FLOOR + h, z), planks);
    }
    y.run(6.0);
    let high = y.fleet.pose(car).unwrap().at[1];
    assert!(y.fleet.status(car).unwrap().asleep, "停稳了会歇着");
    for &(x, h, z) in stand.iter().filter(|s| s.2 < 0) {
        y.set(BlockPos::new(x, FLOOR + h, z), AIR);
    }
    y.run(6.0);
    for &(x, h, z) in &stand {
        y.set(BlockPos::new(x, FLOOR + h, z), AIR);
    }
    y.run(8.0);
    assert!(y.fleet.pose(car).unwrap().at[1] < high - 2.0, "落回地面");
    assert!(tilt(&y, car) < 6.0, "落平：{}", tilt(&y, car));
}
