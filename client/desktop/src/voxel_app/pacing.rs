//! 体素局里跟出帧有关的设置：帧率上限、垂直同步、视距和线程。

use super::Play;
use crate::{overlay::HudInfo, voxel_view as view};
use mw_stream::{rings_for, StreamConfig};

impl Play {
    /// 按设置里的帧率上限和窗口焦点补足这一帧的时间。
    pub(super) fn limit_rate(&mut self) {
        let cap = self.pace_generation();
        let start = std::time::Instant::now();
        self.pacer.wait(cap);
        crate::trace::waited(start.elapsed());
    }

    /// 开局时枚举可用音频输出设备并应用已保存设置。
    pub(super) fn init_settings(&mut self) {
        self.vui
            .ui
            .ui
            .set_audio_devices(crate::sfx::Sfx::list_output_devices());
        self.apply_settings();
    }

    /// 进服回复带来的东西落到游戏里：远景种子；视距按服务端开放范围收，设置值更大时告诉玩家。
    pub(super) fn on_server_limits(&mut self) {
        let Some(session) = self.net.as_ref() else {
            return;
        };
        let land = session.far_land();
        let far = land.map(|l| (l.seed, l.version, l.flat));
        self.game.set_remote_far(far);
        let Some(open) = session.open_radius() else {
            return;
        };
        let wanted = self.vui.ui.ui.settings.render_distance.max(2) as i32;
        let now = wanted.min(open);
        if self.game.view_distance() == now {
            return;
        }
        let detail = self.vui.ui.ui.settings.detail_distance as i32;
        self.game.set_view_distance(now, detail);
        view::fit_fog(&mut self.gpu, now);
        if wanted > open {
            let n = open.to_string();
            self.push_notice(mw_ui::i18n::tr_args("desk.net.view_limited", &[("n", &n)]));
        }
    }

    /// 把设置里的垂直同步、光影、视距和音频选项应用到显示与音效后端。
    pub(super) fn apply_settings(&mut self) {
        self.apply_shaders();
        self.apply_quality();
        let s = &self.vui.ui.ui.settings;
        let (vsync, radius, detail) = (
            s.vsync,
            s.render_distance.max(2) as i32,
            s.detail_distance as i32,
        );
        let bushy = bushy_radius(s);
        let cover = cover_range(s.shown_cover());
        let tilt = s.accessibility.vehicle_tilt;
        let wanted_device = s.output_device.clone();
        // 联机时服务端开放到哪就看到哪，雾和远景跟着收。
        let open = self.net.as_ref().and_then(|n| n.open_radius());
        let radius = open.map_or(radius, |open| radius.min(open));
        self.present = self.gpu.set_vsync(vsync);
        self.game.set_view_distance(radius, detail);
        self.game.set_simulation_distance(s.simulation_distance);
        self.game.set_remote_sim_cap(
            self.net
                .as_ref()
                .and_then(|net| net.server_sim_distance())
                .map(u32::from),
        );
        self.game.set_bushy_leaves(bushy);
        self.game.set_ground_cover(cover);
        self.particles.set_density(s.particles);
        self.game.set_vehicle_tilt(tilt);
        view::fit_fog(&mut self.gpu, radius);
        self.overlay.sfx.apply_settings(s);
        crate::storage::sync_locale(&s.locale);
        if self.overlay.sfx.current_device() != wanted_device.as_deref() {
            match self.overlay.sfx.switch_device(wanted_device.as_deref()) {
                Ok(()) => self.vui.ui.ui.set_audio_notice(None),
                Err(err) => self.vui.ui.ui.set_audio_notice(Some(err)),
            }
            if let Some(msg) = self.overlay.sfx.take_notice() {
                self.set_notice(msg);
            }
        }
    }

    /// 本帧的垂直视野（度）：设置里的视野乘上疾跑的放大系数。
    pub(super) fn fov(&self, sprint_scale: f32) -> f32 {
        if self.command.active() {
            return mw_command::FOV_DEGREES;
        }
        self.vui.ui.ui.settings.fov * sprint_scale
    }

    /// 本帧交给界面库的输入。刚被叠加界面用掉的按键和文字不再往下传。
    pub(super) fn egui_input(&mut self) -> egui::RawInput {
        let mut raw = self.gui.take_egui_input(&self.window);
        raw.events.extend(crate::agent::take_egui_events());
        if self.overlay.take_swallow() | self.command.take_swallow() {
            raw.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Ime(_)
                )
            });
        }
        raw
    }

    /// 远裁剪面：比加载半径多留一截，视距拉远时远景不被裁掉。
    pub(super) fn far(&self) -> f32 {
        let far = (self.game.view_distance() as f32 * 16. * 1.5).max(220.);
        // 大环和巨型建筑比地形看得远。
        let eye = self.game.player().body.pos;
        let far = far.max(self.game.giant_reach(eye.as_vec3()));
        self.command.far().map_or(far, |f| f.max(far))
    }

    /// 帧率交给 HUD；左上角那一行只在设置里开了“显示帧率”或正在测试插帧时有。
    pub(super) fn show_fps(&self, hud: &mut HudInfo<'_>) {
        hud.fps_line = self.fps_line();
        hud.fps = self.display.fps();
    }
}

/// 蓬松树叶的范围（区块）。再远叶簇只剩几个像素，换回方块树叶省显卡。
pub(crate) const BUSHY_CHUNKS: i32 = 4;

fn bushy_radius(settings: &mw_ui::Settings) -> i32 {
    if settings.bushy_leaves {
        BUSHY_CHUNKS
    } else {
        0
    }
}

/// 各档装饰草的三圈范围（区块）。稀疏档不画到最密一档。
fn cover_range(level: mw_ui::settings::GroundCover) -> mw_stream::CoverRings {
    use mw_ui::settings::GroundCover::*;
    match level {
        Off => [0; 3],
        Sparse => [5, 3, 0],
        Standard => mw_stream::cover_rings(9),
        Lush => mw_stream::cover_rings(14),
    }
}

/// 截图与测速工具用的装饰草范围：环境变量 `MW_COVER` 写档位名，缺省为标准。
pub(crate) fn cover_from_env() -> mw_stream::CoverRings {
    cover_range(std::env::var("MW_COVER").unwrap_or_default().into())
}

/// 解析设置中的请求值。实际模拟线程数在读到存档配置后由宿主确定。
pub(super) fn requested_view(settings: &mw_ui::Settings) -> (mw_play::ThreadBudget, StreamConfig) {
    let mode = if settings.thread_auto {
        mw_play::ThreadMode::Auto
    } else {
        mw_play::ThreadMode::Manual {
            sim: settings.sim_threads.max(1) as usize,
            chunks: settings.chunk_threads.max(1) as usize,
        }
    };
    let budget = desktop_budget(
        mode,
        std::thread::available_parallelism().map_or(1, usize::from),
    );
    (budget, view_config_for(settings, budget.chunks))
}

// 至少四个逻辑核时优先给工场两条执行线程，仍给区块与主线程各留一条。
fn desktop_budget(mode: mw_play::ThreadMode, available: usize) -> mw_play::ThreadBudget {
    let mut budget = mode.resolve(available);
    if cfg!(feature = "factory")
        && mode == mw_play::ThreadMode::Auto
        && available >= 4
        && budget.sim == 1
    {
        budget.sim = 2;
        if budget.chunks > 1 {
            budget.chunks -= 1;
        } else {
            budget.reserved -= 1;
        }
    }
    budget
}

/// 按给定设置与区块线程数构造流式加载配置。
fn view_config_for(settings: &mw_ui::Settings, chunk_threads: usize) -> StreamConfig {
    let radius_h = settings.render_distance.max(2) as i32;
    let threads = chunk_threads.max(1);
    StreamConfig {
        radius_h,
        lod: rings_for(radius_h, settings.detail_distance as i32),
        threads,
        max_generating: threads * 4,
        ..StreamConfig::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "factory")]
    #[test]
    fn factory_budget_preserves_room_for_stream_and_main() {
        for n in 1..=128 {
            let budget = desktop_budget(mw_play::ThreadMode::Auto, n);
            assert_eq!(budget.sim > 1, n >= 4);
            assert!(budget.chunks >= 1 && budget.reserved >= 1);
            assert!(budget.sim + budget.chunks + budget.reserved <= n.max(3));
        }
    }

    #[test]
    fn manual_view_and_request_use_the_same_budget() {
        let settings = mw_ui::Settings {
            thread_auto: false,
            sim_threads: 4,
            chunk_threads: 3,
            ..Default::default()
        };
        let (requested, cfg) = requested_view(&settings);
        assert_eq!((requested.sim, requested.chunks), (4, 3));
        assert_eq!((cfg.threads, cfg.max_generating), (3, 12));
    }
}
