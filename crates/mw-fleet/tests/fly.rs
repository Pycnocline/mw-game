//! 飞机：只按前进和抬头就能起飞，能转弯，也能完整落地。
mod common;
use common::{Yard, FLOOR};
use mw_fleet::{Controls, Heading, Kit, SpaceKey};
use mw_motion::Pose;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};

fn deploy(y: &mut Yard, z: i32) -> SpaceKey {
    let plan = mw_vehicle_plan::plan("plane").unwrap();
    let lookup = |n: &str| y.registry.lookup(n);
    let kit = Kit::build(plan.cells(), plan.core(), &lookup).unwrap();
    let free = |b: BlockId| b == AIR;
    let at = (BlockPos::new(0, FLOOR + 1, z), Heading::North);
    y.fleet
        .deploy(&y.world, &mut y.spaces, &y.catalog, &kit, at, &free)
        .unwrap()
}

/// 一条朝北的长跑道，上面留出足够高的空中。
fn runway() -> Yard {
    let mut y = Yard::new();
    let grass = y.id("base:grass");
    for x in -8..8 {
        for z in -60..10 {
            for h in -1..12 {
                let at = ChunkPos::new(x, h, z);
                if y.world.chunk(at).is_none() {
                    let land = (h + 1) * 16 <= FLOOR + 1;
                    let mut c = Chunk::filled(if land { grass } else { AIR });
                    if !land && h * 16 <= FLOOR {
                        for i in 0..256 {
                            for v in 0..=FLOOR - h * 16 {
                                c.set(BlockPos::new(i % 16, v, i / 16).local(), grass);
                            }
                        }
                    }
                    y.world.insert_chunk(at, c);
                }
            }
        }
    }
    y
}

fn hold(y: &mut Yard, plane: SpaceKey, (throttle, lift, steer): (f32, f32, f32), secs: f32) {
    let levers = Controls {
        throttle,
        steer,
        lift,
        brake: false,
        manned: true,
    };
    y.fleet.control(plane, levers);
    y.run(secs);
}

fn speed(p: &Pose) -> f64 {
    p.velocity.iter().map(|v| v * v).sum::<f64>().sqrt()
}

#[test]
fn forward_and_up_from_a_standstill_takes_off() {
    let mut y = runway();
    let plane = deploy(&mut y, 80);
    y.run(1.5);
    let from = y.fleet.pose(plane).unwrap().at;
    hold(&mut y, plane, (1.0, 1.0, 0.0), 6.0);
    let at = y.fleet.pose(plane).unwrap().at;
    assert!(at[1] - from[1] > 2.0, "六秒离地：{}", at[1] - from[1]);
    assert!(from[2] - at[2] < 90.0, "跑道不长：{}", from[2] - at[2]);
    hold(&mut y, plane, (1.0, 1.0, 0.0), 8.0);
    let high = y.fleet.pose(plane).unwrap().at[1];
    assert!(high - at[1] > 12.0, "一直爬升：{}", high - at[1]);
}

#[test]
fn it_flies_level_turns_and_lands_whole() {
    let mut y = runway();
    let plane = deploy(&mut y, 80);
    let whole = y.spaces.get(plane).unwrap().cells().len();
    y.run(1.5);
    let ground = y.fleet.pose(plane).unwrap().at[1];
    hold(&mut y, plane, (1.0, 1.0, 0.0), 14.0);
    // 松开抬头、左右转一转，都不掉高度。
    for (throttle, steer, secs) in [(1.0, 0.0, 6.0), (1.0, 0.4, 1.5), (1.0, -0.4, 1.5)] {
        let was = y.fleet.pose(plane).unwrap().at[1];
        hold(&mut y, plane, (throttle, 0.0, steer), secs);
        let p = y.fleet.pose(plane).unwrap();
        assert!(p.at[1] > was - 1.0, "{was} {}", p.at[1]);
        assert!(speed(&p) > 12.0, "{}", speed(&p));
    }
    // 收油门压头，快到地面时轻轻拉平。
    for (throttle, lift, secs) in [(0.4, -0.5, 3.0), (0.4, -0.3, 3.0), (0.2, 0.2, 6.0)] {
        hold(&mut y, plane, (throttle, lift, 0.0), secs);
    }
    hold(&mut y, plane, (0.0, 0.2, 0.0), 12.0);
    let p = y.fleet.pose(plane).unwrap();
    assert!((p.at[1] - ground).abs() < 1.5, "落地：{}", p.at[1] - ground);
    assert_eq!(y.spaces.get(plane).unwrap().cells().len(), whole);
}
