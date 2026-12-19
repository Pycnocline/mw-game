//! 把游戏状态整理成 HUD 要显示的信息。

use crate::{gameui::GameUi, overlay::HudInfo, survival::Mode};
use mw_play::VoxelGame;

pub fn hud_info<'a>(
    game: &VoxelGame,
    ui: &GameUi,
    notice: Option<&'a str>,
    perf: (&'a str, f32, Option<f32>),
) -> HudInfo<'a> {
    let player = game.player();
    let body = &player.body;
    let stats = game.stats();
    HudInfo {
        pos: body.pos,
        yaw: player.look.yaw,
        pitch: player.look.pitch,
        creative: ui.mode() == Mode::Creative,
        flying: body.flying,
        sprinting: body.sprinting,
        speed: glam::Vec2::new(body.vel.x, body.vel.z).length(),
        speed_scale: game.speed_scale(),
        loaded: stats.loaded,
        meshes: stats.live_meshes,
        notice,
        build: env!("CARGO_PKG_VERSION"),
        present: perf.0,
        frame_ms: perf.1,
        gpu_ms: perf.2,
        hunger: Some(game.hunger_view()).filter(|h| h.max > 0 && ui.mode() != Mode::Creative),
        vitals: Some(game.vitals_view()).filter(|v| v.dead || ui.mode() != Mode::Creative),
        hotbar: ui.hotbar_bounds(),
        gui_scale: ui.scale(),
        show_fps: false,
        fps: 0.,
        extra: Vec::new(),
    }
}
