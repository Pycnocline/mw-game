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
        biome: game.biome_label_at(body.pos.floor().as_ivec3()),
        yaw: player.look.yaw,
        pitch: player.look.pitch,
        creative: ui.mode() == Mode::Creative,
        flying: body.flying,
        sprinting: body.sprinting,
        speed: glam::Vec2::new(body.vel.x, body.vel.z).length(),
        speed_scale: game.speed_scale(),
        cruise: game.cruise_view(),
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
        fps_line: None,
        fps: 0.,
        prompt_hint: None,
        dash: Vec::new(),
        in_lava: game.head_in_lava(player.camera().eye.as_vec3()),
        extra: Vec::new(),
    }
}

/// 组装 F3 面板的体素渲染统计行。
pub fn render_stats_line(stats: mw_graphics::VoxelStats) -> String {
    mw_ui::i18n::tr_args(
        "desk.flow.render_line",
        &[
            ("visible", &stats.visible_chunks.to_string()),
            ("drawn", &stats.drawn_chunks.to_string()),
            ("truncated", &stats.truncated_chunks.to_string()),
            ("draws", &stats.draw_calls.to_string()),
            ("pages", &stats.arena_pages.to_string()),
        ],
    )
}

/// 组装 F3 面板的线程预算与世界配置行。
pub fn threads_line(game: &VoxelGame, auto: bool) -> String {
    let b = game.thread_budget();
    let sim = b.sim;
    #[cfg(feature = "factory")]
    let sim = sim.max(game.industry_threads());
    let mode = mw_ui::i18n::tr(if auto {
        "settings.val.auto"
    } else {
        "settings.val.manual"
    });
    let profile = mw_ui::i18n::tr(match game.profile.sim {
        mw_play::SimMode::Stable => "ui.title.profile_stable",
        mw_play::SimMode::Test => "ui.title.profile_test",
    });
    mw_ui::i18n::tr_args(
        "desk.flow.threads_line",
        &[
            ("sim", &sim.to_string()),
            ("chunks", &b.chunks.to_string()),
            ("reserved", &b.reserved.to_string()),
            ("mode", &mode),
            ("profile", &profile),
        ],
    )
}
