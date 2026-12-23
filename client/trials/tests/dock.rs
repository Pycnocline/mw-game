//! 试玩场景里的卡车：直着开到站台边刹住，两个对接口各送各的。

use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::FLAT_SURFACE;
use std::time::Duration;

/// 卡车的驾驶座和站台的两个口，相对地面。
const CORE: [i32; 3] = [18, 3, -17];
const SHED_IN: [i32; 3] = [23, 3, -43];
const SHED_OUT: [i32; 3] = [23, 3, -44];

fn at([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(x, FLAT_SURFACE as i32 + y, z)
}

fn run(game: &mut VoxelGame, keys: &FrameInput, frames: u32) {
    for _ in 0..frames {
        game.frame(keys, 1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn count(game: &mut VoxelGame, at: BlockPos, item: &str) -> u32 {
    let item = game.items().id(item).unwrap().0;
    let chest = game.chest_at(at).expect("对接口");
    let n = chest.read().unwrap().count_of(item);
    n
}

#[test]
fn the_truck_trades_cargo_at_the_station() {
    let dir = std::env::temp_dir().join(format!("mw-truck-{}", std::process::id()));
    mw_trials::build("vehicles", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 5,
        radius_v: 2,
        threads: 4,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    mw_showcase::ctx::goto(&mut game, at([18, 8, -20])).unwrap();
    run(&mut game, &FrameInput::default(), 150);
    let seat = game.block(at(CORE)).and_then(|b| game.registry().def(b));
    assert!(seat.is_some_and(|d| d.name.starts_with("base:vehicle_core")));
    let key = game.launch_vehicle(at(CORE)).unwrap();
    let from = game.vehicle_pose(key).unwrap().at;

    let mut go = FrameInput::default();
    go.movement.forward = 1.0;
    let mut brake = FrameInput::default();
    brake.movement.jump = true;
    let ahead = |g: &VoxelGame| from[2] - g.vehicle_pose(key).unwrap().at[2];
    // 慢慢开，快到了就刹车，停下还差得远再往前挪。
    for _ in 0..60 * 40 {
        let pose = game.vehicle_pose(key).unwrap();
        let left = 30.0 - ahead(&game);
        if left < 1.0 && pose.velocity[2].abs() < 0.1 {
            break;
        }
        let keys = if left > pose.velocity[2].powi(2) / 8.0 + 0.5 {
            &go
        } else {
            &brake
        };
        run(&mut game, keys, 1);
    }
    let gone = ahead(&game);
    assert!((gone - 30.0).abs() < 1.5, "没停在站台边：开了 {gone:.1} 格");
    run(&mut game, &brake, 60 * 8);
    assert_eq!(count(&mut game, at(SHED_IN), "cobble"), 256, "没有卸货");
    assert_eq!(count(&mut game, at(SHED_OUT), "coal"), 0, "没有装车");
    drop(game);
    std::fs::remove_dir_all(&dir).unwrap();
}
