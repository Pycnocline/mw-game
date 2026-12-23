//! 暂停菜单：单机停住时间，联机时本人照常下落。

use super::*;
use mw_world::{Chunk, ChunkPos, ChunkSource, LocalPos};
use std::sync::Arc;

struct Pending;
impl ChunkSource for Pending {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!("区块由测试装入")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

/// 地面在 y=1，人悬在它上方 `height` 格。
fn airborne(height: f32) -> VoxelGame {
    let cfg = StreamConfig {
        threads: 1,
        radius_h: 1,
        radius_v: 1,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Pending),
        glam::Vec3::ZERO,
        cfg,
        Default::default(),
    )
    .unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 0, z), stone);
        }
    }
    game.apply_remote_spawn([8.5, 1. + height, 8.5]);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), floor);
    assert!(game.remote_ready());
    game
}

fn open_menu(online: bool, hosted: bool, game: &mut VoxelGame) -> VoxelUi {
    let mut vui = VoxelUi::new(game).unwrap();
    vui.local.online = online;
    vui.set_hosted(hosted);
    let ctx = egui::Context::default();
    let esc = egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    vui.run(game, &ctx, sized(Default::default()), &|_| {});
    let raw = egui::RawInput {
        events: vec![esc],
        ..Default::default()
    };
    vui.run(game, &ctx, sized(raw), &|_| {});
    assert!(vui.ui.paused(), "暂停菜单打开了");
    vui
}

/// 菜单开着过两秒游戏时间后脚底的高度。
fn height_after_two_seconds(online: bool, hosted: bool) -> f32 {
    let mut game = airborne(10.);
    let mut vui = open_menu(online, hosted, &mut game);
    for _ in 0..40 {
        vui.frame(&mut game, &FrameInput::default(), 0.05);
    }
    game.player().body.pos.y as f32
}

#[test]
fn the_pause_menu_does_not_hold_an_online_player_in_the_air() {
    assert!((height_after_two_seconds(true, false) - 1.).abs() < 0.01);
}

#[test]
fn the_pause_menu_still_freezes_a_single_player_world() {
    assert_eq!(height_after_two_seconds(false, false), 11.);
    // 本地宿主也走联机那条路，但服务端跟着菜单停住了。
    assert_eq!(height_after_two_seconds(true, true), 11.);
}
