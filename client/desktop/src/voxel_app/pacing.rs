//! 体素局的出帧节奏：垂直同步和帧率上限。

use super::Play;
use crate::{overlay::HudInfo, voxel_view as view};
use mw_stream::{rings_for, StreamConfig};
use std::time::{Duration, Instant};

impl Play {
    /// 按设置里的帧率上限补足这一帧的时间；不限时直接返回。
    pub(super) fn limit_rate(&mut self) {
        let cap = self.vui.ui.ui.settings.fps_cap;
        if cap == 0 {
            self.next_frame = Instant::now();
            return;
        }
        let step = Duration::from_secs_f64(1. / f64::from(cap));
        self.next_frame += step;
        let now = Instant::now();
        if self.next_frame < now {
            // 落后太多就不追赶，免得解除卡顿后猛冲。
            self.next_frame = now;
            return;
        }
        // 睡到快到点，最后一小段忙等，避免系统计时粗糙造成抖动。
        let spin = Duration::from_micros(1500);
        if let Some(sleep) = (self.next_frame - now).checked_sub(spin) {
            std::thread::sleep(sleep);
        }
        while Instant::now() < self.next_frame {
            std::hint::spin_loop();
        }
    }

    /// 开局时枚举可用音频输出设备并应用已保存设置。
    pub(super) fn init_settings(&mut self) {
        self.vui
            .ui
            .ui
            .set_audio_devices(crate::sfx::Sfx::list_output_devices());
        self.apply_settings();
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
        let wanted_device = s.output_device.clone();
        self.present = self.gpu.set_vsync(vsync);
        self.game.set_view_distance(radius, detail);
        self.game.set_bushy_leaves(bushy);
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
        self.vui.ui.ui.settings.fov * sprint_scale
    }

    /// 远裁剪面：比加载半径多留一截，视距拉远时远景不被裁掉。
    pub(super) fn far(&self) -> f32 {
        (self.game.view_distance() as f32 * 16. * 1.5).max(220.)
    }

    /// 设置里开了“显示帧率”就把它交给 HUD。
    pub(super) fn show_fps(&self, hud: &mut HudInfo<'_>) {
        hud.show_fps = self.vui.ui.ui.settings.show_fps;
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
