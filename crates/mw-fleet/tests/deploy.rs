//! 放下现成的载具。
mod common;

use common::{Yard, FLOOR};
use mw_fleet::{Controls, Heading, Kit, SpaceKey, Stop};
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};

const HEADINGS: [(Heading, [i32; 2]); 4] = [
    (Heading::North, [0, -1]),
    (Heading::East, [1, 0]),
    (Heading::South, [0, 1]),
    (Heading::West, [-1, 0]),
];

/// 贴着地面放的位置。
const SPOT: BlockPos = BlockPos {
    x: 5,
    y: FLOOR + 1,
    z: 5,
};

/// 五乘七的木板，四角有轮子，核心靠后，这样前后分得清。
fn kit(y: &Yard) -> Kit {
    let mut cells = Vec::new();
    for x in 0..5 {
        for z in 0..7 {
            let name = match (x, z) {
                (2, 4) => "base:vehicle_core",
                (1 | 3, 2) => "base:vehicle_engine",
                _ => "base:planks",
            };
            cells.push(([x, 1, z], name));
            if [0, 4].contains(&x) && [0, 6].contains(&z) {
                cells.push(([x, 0, z], "base:vehicle_wheel"));
            }
        }
    }
    Kit::build(cells, [2, 1, 4], &|n| y.registry.lookup(n)).unwrap()
}

fn deploy(y: &mut Yard, at: BlockPos, heading: Heading) -> Result<SpaceKey, Stop> {
    let kit = kit(y);
    let free = |b: BlockId| b == AIR;
    y.fleet.deploy(
        &y.world,
        &mut y.spaces,
        &y.catalog,
        &kit,
        (at, heading),
        &free,
    )
}

#[test]
fn stands_in_front_and_drives_away() {
    for (heading, [x, z]) in HEADINGS {
        let mut y = Yard::new();
        let key = deploy(&mut y, SPOT, heading).unwrap();
        // 核心在车尾前面两格。
        let core = y.fleet.pose(key).unwrap().point_out([0.5, 0.0, 0.5]);
        let want = [
            f64::from(SPOT.x + 2 * x) + 0.5,
            f64::from(SPOT.y + 1),
            f64::from(SPOT.z + 2 * z) + 0.5,
        ];
        for (a, b) in core.iter().zip(want) {
            assert!((a - b).abs() < 1e-6, "{heading:?} {core:?}");
        }
        let go = Controls {
            throttle: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        };
        y.fleet.control(key, go);
        y.run(2.0);
        let now = y.fleet.pose(key).unwrap().point_out([0.5, 0.0, 0.5]);
        let along = (now[0] - core[0]) * f64::from(x) + (now[2] - core[2]) * f64::from(z);
        assert!(along > 3.0, "{heading:?} 只走了 {along}");
    }
}

#[test]
fn footprint_covers_exactly_what_is_needed() {
    let mut y = Yard::new();
    let kit = kit(&y);
    let spots: Vec<BlockPos> = kit.footprint(SPOT, Heading::East).collect();
    assert!(spots
        .iter()
        .all(|p| (5..12).contains(&p.x) && (3..8).contains(&p.z)));
    // 占位格子之外全是墙也放得下。
    let plank = y.id("base:planks");
    for x in 3..14 {
        for z in 1..10 {
            for h in 0..2 {
                let p = SPOT.offset([x - SPOT.x, h, z - SPOT.z]);
                if !spots.contains(&p) {
                    y.set(p, plank);
                }
            }
        }
    }
    deploy(&mut y, SPOT, Heading::East).unwrap();
}

#[test]
fn climbs_over_bumps_and_refuses_walls_and_other_crafts() {
    let mut y = Yard::new();
    let plank = y.id("base:planks");
    y.set(SPOT.offset([0, 1, -3]), plank);
    let key = deploy(&mut y, SPOT, Heading::North).unwrap();
    assert!(y.fleet.pose(key).unwrap().at[1] > f64::from(SPOT.y + 1));
    // 同一个地方已经有一辆：抬高几格也还是撞上。
    let mut y = Yard::new();
    deploy(&mut y, SPOT, Heading::North).unwrap();
    for h in 2..8 {
        y.set(SPOT.offset([0, h, -3]), plank);
    }
    assert_eq!(deploy(&mut y, SPOT, Heading::North), Err(Stop::Crowded));
    assert_eq!(y.spaces.iter().count(), 1);
    // 没加载的地方不放。
    let far = BlockPos::new(500, SPOT.y, 0);
    let refused = deploy(&mut y, far, Heading::North);
    assert!(matches!(refused, Err(Stop::Unloaded(_))));
}

#[test]
fn kit_names_must_be_known() {
    let y = Yard::new();
    let cells = [([0; 3], "base:moon_rock")];
    let built = Kit::build(cells, [0; 3], &|n| y.registry.lookup(n));
    assert_eq!(built, Err("base:moon_rock".to_owned()));
    let mut y = y;
    let no_seat = Kit::build([([0; 3], "base:planks")], [0; 3], &|n| y.registry.lookup(n));
    let no_seat = no_seat.unwrap();
    let to = (SPOT, Heading::North);
    let free = |b: BlockId| b == AIR;
    let refused = y
        .fleet
        .deploy(&y.world, &mut y.spaces, &y.catalog, &no_seat, to, &free);
    assert_eq!(refused, Err(Stop::NoCore));
}

/// 现成的飞艇没有机翼和陀螺仪，也要能升、能走、不翻。
#[test]
fn the_airship_climbs_and_cruises_level() {
    let mut y = Yard::new();
    let plan = mw_vehicle_plan::plan("airship").unwrap();
    let kit = Kit::build(plan.cells().collect::<Vec<_>>(), plan.core(), &|n| {
        y.registry.lookup(n)
    })
    .unwrap();
    let free = |b: BlockId| b == AIR;
    let to = (BlockPos::new(0, FLOOR + 1, 30), Heading::North);
    let key = y
        .fleet
        .deploy(&y.world, &mut y.spaces, &y.catalog, &kit, to, &free)
        .unwrap();
    let from = y.fleet.pose(key).unwrap();
    let mut level = 1.0f64;
    let mut fly = |y: &mut Yard, lift: f32, throttle: f32, beats: u32| {
        let go = Controls {
            lift,
            throttle,
            brake: false,
            manned: true,
            ..Controls::default()
        };
        y.fleet.control(key, go);
        for _ in 0..beats {
            y.run(0.25);
            let up = y.fleet.pose(key).unwrap().way_out([0.0, 1.0, 0.0]);
            level = level.min(up[1]);
        }
    };
    fly(&mut y, 1.0, 0.0, 10);
    fly(&mut y, 0.0, 1.0, 20);
    let now = y.fleet.pose(key).unwrap();
    assert!(now.at[1] > from.at[1] + 3.0, "没升起来：{:?}", now.at);
    assert!(now.at[2] < from.at[2] - 8.0, "没往前走：{:?}", now.at);
    assert!(level > 0.94, "歪了 {:.0} 度", level.acos().to_degrees());
}
