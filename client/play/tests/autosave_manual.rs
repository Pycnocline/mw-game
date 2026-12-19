//! 宿主接管自动存档：到期只发信号，不由本包单独写盘；宿主保存后世界与玩家位置同时落盘。

use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use std::path::PathBuf;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn open(tag: &str) -> (VoxelGame, PathBuf) {
    let dir = std::env::temp_dir().join(format!("mw-autosave-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let game = VoxelGame::open_with(&Default::default(), Some(dir.clone()), 7, cfg()).unwrap();
    (game, dir)
}

fn has_player_record(dir: &std::path::Path) -> bool {
    std::fs::read_to_string(dir.join("world.txt")).is_ok_and(|t| t.contains("player"))
}

#[test]
fn manual_autosave_only_signals_and_host_save_persists() {
    let (mut game, dir) = open("manual");
    game.set_manual_autosave(true);
    assert!(!has_player_record(&dir));
    let out = game.frame(&FrameInput::default(), 31.);
    assert!(out.autosave_due);
    assert!(!has_player_record(&dir), "本包不应自己写盘");
    game.save().unwrap();
    assert!(has_player_record(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn default_autosave_still_writes_by_itself() {
    let (mut game, dir) = open("default");
    let out = game.frame(&FrameInput::default(), 31.);
    assert!(!out.autosave_due);
    assert!(has_player_record(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}
