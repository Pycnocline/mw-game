use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos};
use std::path::PathBuf;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-play-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn run(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn edits_and_position_survive_closing_and_reopening() {
    let d = dir("reopen");
    let (spot, feet, new) = {
        let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
        run(&mut g, 300);
        let feet = g.player().body.pos;
        let spot = BlockPos::new(
            feet.x.floor() as i32 + 1,
            feet.y.floor() as i32 - 2,
            feet.z.floor() as i32,
        );
        let old = g.block(spot).expect("脚边区块已加载");
        let new = if old == BlockId(1) {
            BlockId(2)
        } else {
            BlockId(1)
        };
        assert!(g.set_block(spot, new).is_some());
        g.save().unwrap();
        (spot, feet, new)
    };
    assert!(d.join("world.txt").exists());
    let mut g = VoxelGame::open(Some(d.clone()), 999, cfg()).unwrap();
    assert!(
        (g.player().body.pos - feet).length() < 1e-3,
        "回到存档时的位置"
    );
    run(&mut g, 300);
    assert_eq!(g.block(spot), Some(new), "改动还在");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn without_a_save_directory_nothing_is_written() {
    let mut g = VoxelGame::new(2026, cfg()).unwrap();
    run(&mut g, 5);
    assert!(g.save().is_ok());
}
