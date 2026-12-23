//! 开局：在已有窗口上装配世界、叠层与界面；失败时把窗口外壳原样归还。

use super::{Play, Shell};
use crate::{overlay::Overlay, voxel_ui::VoxelUi, voxel_view as view};
use glam::Vec2;
use mw_play::VoxelGame;
use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, Instant},
};

#[cfg(feature = "trials")]
use super::pacing;
use super::{gamepad, shaders};

impl Play {
    #[cfg(feature = "trials")]
    /// 在已有的窗口上开一局：`world` 为存档目录（没有则不存档），`seed` 与 `profile` 只在新世界时起作用。
    #[allow(clippy::result_large_err)] // 失败时原样归还窗口外壳以返回标题或回退下一存档
    #[allow(clippy::too_many_arguments)] // 每项都是开局的独立选择
    pub(super) fn open(
        mut shell: Shell,
        world: Option<PathBuf>,
        seed: i64,
        profile: mw_play::WorldProfile,
        packs: Option<mw_ui::PackSelection>,
        tier: mw_graphics::voxel::pack::Tier,
        is_new: bool,
        preset: Option<&'static str>,
    ) -> Result<Self, (Shell, String)> {
        let existed = world.as_ref().is_some_and(|d| d.exists());
        let settings = crate::storage::load_settings().0;
        crate::storage::apply_locale(&settings.locale);
        let mut radius_h = 0;
        let setup = (|| -> Result<_, String> {
            let (models, problems) = crate::voxel_pack::models();
            problems.iter().for_each(|p| eprintln!("{p}"));
            let (budget, view_cfg) = pacing::requested_view(&settings);
            radius_h = view_cfg.radius_h;
            let mut game = open_game(
                &models,
                world.clone(),
                seed,
                view_cfg,
                profile,
                packs,
                budget,
                preset,
            )?;
            game.set_manual_autosave(true);
            game.set_background_save()?;
            let mut overlay = Overlay::new(world.clone());
            overlay.load_home(&mut game);
            overlay.start_audio_with_device(
                crate::voxel_pack::pack_dir(),
                settings.output_device.as_deref(),
            );
            overlay.load_vitals(&mut game);
            let vui = VoxelUi::in_world(&game)?;
            let shaders = shaders::Shaders::start(&mut shell.gpu, &game, tier, settings.shaders)?;
            Ok((game, overlay, vui, shaders))
        })();
        let (game, overlay, vui, shaders) = match setup {
            Ok(ready) => ready,
            Err(e) => {
                if let Some(dir) = world.as_deref().filter(|_| is_new && !existed) {
                    let _ = std::fs::remove_dir_all(dir);
                }
                return Err((shell, e));
            }
        };
        Ok(Self::assemble(
            shell,
            world,
            game,
            overlay,
            vui,
            shaders,
            radius_h,
            settings.thread_auto,
        ))
    }

    /// 把已装配完毕的世界、音频、界面与着色器打包为可玩的 `Play`，并重置局内计时。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn assemble(
        mut shell: Shell,
        world: Option<PathBuf>,
        game: VoxelGame,
        overlay: Overlay,
        vui: VoxelUi,
        shaders: shaders::Shaders,
        radius_h: i32,
        thread_auto: bool,
    ) -> Self {
        view::fit_fog(&mut shell.gpu, radius_h);
        let (window, gui, gpu, pacer) = shell.into_parts();
        let focused = window.has_focus();
        window.request_redraw();
        let now = Instant::now();
        let mut play = Self {
            window,
            gui,
            gpu,
            world,
            game,
            vui,
            notices: mw_ui::NoticeQueue::new(),
            keys: HashSet::new(),
            last: now,
            pacer,
            display: Default::default(),
            present: String::new(),
            shaders,
            generation: Default::default(),
            weather: Default::default(),
            particles: Default::default(),
            blasts: Default::default(),
            moving: Default::default(),
            hand: Default::default(),
            start: now,
            locked: false,
            mouse: Vec2::ZERO,
            scroll: 0,
            slot: None,
            attack: false,
            shot: false,
            pick: false,
            using: false,
            use_pressed: false,
            holding: String::new(),
            overlay,
            cursor_state: super::cursor::CursorState::new(focused),
            ime: false,
            sprint_tap: false,
            input: Default::default(),
            looked_at: None,
            extensions: crate::extensions::build(),
            interact_item: None,
            preedit: false,
            touch: Default::default(),
            cursor: (0., 0.),
            left_down: false,
            leave: false,
            perf: false,
            pad: gamepad::GamepadInput::new(),
            pad_ui: Vec::new(),
            net: None,
            host: None,
            peers: Default::default(),
            last_loaded_sync: now,
            remote_inv: Default::default(),
            thread_auto,
            ready: None,
            immediate: true,
            command: Default::default(),
        };
        crate::diag::set_world_meta("local", true, play.game.enabled_modules());
        let notices = play.game.take_save_notices();
        play.show_save_notices(notices);
        play.notices.extend(play.vui.take_notices(), now);
        let undrawn = play.game.undrawn_machines();
        if undrawn > 0 {
            let count = undrawn.to_string();
            let text = mw_ui::i18n::tr_args("desk.pack.stale", &[("count", &count)]);
            play.push_notice_for(text, Duration::from_secs(30));
        }
        play.init_settings();
        play.sync_cursor();
        play
    }
}

// 只有建档携带显式选择，继续游戏和打开指定存档都交给游戏按清单恢复。
#[cfg(any(test, feature = "trials"))]
#[allow(clippy::too_many_arguments)]
fn open_game(
    models: &mw_scene::voxel::models::Models,
    world: Option<PathBuf>,
    seed: i64,
    view_cfg: mw_stream::StreamConfig,
    profile: mw_play::WorldProfile,
    packs: Option<mw_ui::PackSelection>,
    budget: mw_play::ThreadBudget,
    preset: Option<&str>,
) -> Result<VoxelGame, String> {
    let mut ignore = |_| {};
    open_game_with_progress(
        models,
        world,
        seed,
        view_cfg,
        profile,
        packs,
        budget,
        preset,
        &mut ignore,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn open_game_with_progress(
    models: &mw_scene::voxel::models::Models,
    world: Option<PathBuf>,
    seed: i64,
    view_cfg: mw_stream::StreamConfig,
    profile: mw_play::WorldProfile,
    packs: Option<mw_ui::PackSelection>,
    budget: mw_play::ThreadBudget,
    preset: Option<&str>,
    on_stage: &mut dyn FnMut(mw_play::OpenStage),
) -> Result<VoxelGame, String> {
    let flags = |sel: mw_ui::PackSelection| {
        mw_play::PackConfig::from_flags(sel.factory, sel.vault, sel.farm, sel.husbandry, sel.combat)
    };
    let selection = packs.map(|sel| (flags(sel), mw_play::MissingPackPolicy::KeepDormant));
    VoxelGame::open_with_progress(
        mw_play::OpenRequest {
            models,
            save_dir: world,
            seed,
            cfg: view_cfg,
            profile,
            packs: selection,
            budget,
            preset,
        },
        on_stage,
    )
}

#[cfg(test)]
mod tests;
