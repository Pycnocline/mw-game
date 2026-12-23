//! 双塔天桥的升降台：从地面一层层跳到顶层台面，再潜行回到地面。

use glam::DVec3;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_worldgen::FLAT_SURFACE;

/// 左塔的塔心。
const X: f32 = -51.5;
const Z: f32 = 0.5;

fn run(game: &mut VoxelGame, input: &FrameInput, frames: u32) {
    for _ in 0..frames {
        game.frame(input, 1. / 60.);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// 脚底相对地面的高度。
fn height(game: &mut VoxelGame) -> f32 {
    (game.player_mut().body.pos.y - FLAT_SURFACE as f64) as f32
}

/// 按一次再松开，直到高度不再变化；返回每次到达的高度。
fn ride(game: &mut VoxelGame, key: FrameInput) -> Vec<f32> {
    let mut stops = Vec::new();
    for _ in 0..16 {
        let before = height(game);
        run(game, &key, 2);
        run(game, &FrameInput::default(), 90);
        let after = height(game);
        if (after - before).abs() < 2. {
            break;
        }
        stops.push(after);
    }
    stops
}

#[test]
fn pads_reach_the_top_deck_and_come_back() {
    let dir = std::env::temp_dir().join(format!("mw-sky-lift-{}", std::process::id()));
    mw_trials::build("sky_towers", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 3,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    let start = DVec3::new(f64::from(X), FLAT_SURFACE as f64 + 1.5, f64::from(Z));
    mw_showcase::ctx::goto(
        &mut game,
        mw_world::BlockPos::new(-52, FLAT_SURFACE as i32 + 1, 0),
    )
    .unwrap();
    game.teleport(start);
    run(&mut game, &FrameInput::default(), 90);
    let mut jump = FrameInput::default();
    jump.movement.jump = true;
    let up = ride(&mut game, jump);
    eprintln!("上行 {up:?}");
    let last = *up.last().expect("一层都没上去");
    assert!((last - 274.).abs() < 0.5, "没到顶层台面：{up:?}");
    let mut sneak = FrameInput::default();
    sneak.movement.sneak = true;
    let down = ride(&mut game, sneak);
    eprintln!("下行 {down:?}");
    assert!((height(&mut game) - 2.).abs() < 0.5, "没回到地面：{down:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
