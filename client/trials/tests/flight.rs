//! 试玩场景里的飞机：新手只按前进和抬头也要能飞起来。

use mw_play::{Craft, DashHint, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::FLAT_SURFACE;
use std::time::Duration;

/// 场景里飞机停在哪。
const PLANE: [i32; 2] = [40, -14];

fn find_core(game: &VoxelGame) -> Option<BlockPos> {
    let [x, z] = PLANE;
    let cells = (-12..=12).flat_map(|dx| (-12..=12).map(move |dz| (dx, dz)));
    cells
        .flat_map(|(dx, dz)| {
            (0..12).map(move |y| BlockPos::new(x + dx, FLAT_SURFACE as i32 + y, z + dz))
        })
        .find(|&p| {
            let def = game.block(p).and_then(|b| game.registry().def(b));
            def.is_some_and(|d| d.name.starts_with("base:vehicle_core"))
        })
}

#[test]
fn the_parked_plane_takes_off_with_two_keys() {
    let dir = std::env::temp_dir().join(format!("mw-flight-{}", std::process::id()));
    mw_trials::build("vehicles", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 6,
        radius_v: 2,
        threads: 4,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    let [x, z] = PLANE;
    let near = BlockPos::new(x, FLAT_SURFACE as i32 + 4, z);
    mw_showcase::ctx::goto(&mut game, near).unwrap();
    for _ in 0..200 {
        game.frame(&FrameInput::default(), 1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(3));
    }
    let core = find_core(&game).expect("飞机停在跑道上");
    let key = game.launch_vehicle(core).unwrap();
    let from = game.vehicle_pose(key).unwrap().at;
    let mut keys = FrameInput::default();
    keys.movement.forward = 1.0;
    keys.movement.jump = true;
    let mut hints = Vec::new();
    for _ in 0..60 * 12 {
        game.frame(&keys, 1.0 / 60.0);
        // 给加载区块的线程留点时间，真玩时一帧也有这么长。
        std::thread::sleep(Duration::from_millis(4));
        let dash = game.vehicle_dash().expect("坐着就有仪表盘");
        assert_eq!(dash.craft, Craft::Plane);
        hints.extend(dash.hint);
    }
    let at = game.vehicle_pose(key).unwrap().at;
    println!(
        "十二秒升到 {:.0} 格，走了 {:.0} 格",
        at[1] - from[1],
        from[2] - at[2]
    );
    assert!(at[1] - from[1] > 10.0, "飞起来了：{from:?} {at:?}");
    assert!(matches!(hints[0], DashHint::Faster(_)), "先提示加速");
    assert!(hints.contains(&DashHint::PullUp), "够快了提示抬头");
    drop(game);
    let _ = std::fs::remove_dir_all(dir);
}
