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

    /// 把设置里的垂直同步应用到显示表面，并记下实际的呈现模式。
    pub(super) fn apply_settings(&mut self) {
        let s = &self.vui.ui.ui.settings;
        let (vsync, radius, detail) = (
            s.vsync,
            s.render_distance.max(2) as i32,
            s.detail_distance as i32,
        );
        self.present = self.gpu.set_vsync(vsync);
        self.game.set_view_distance(radius, detail);
        view::fit_fog(&mut self.gpu, radius);
        self.overlay.sfx.apply_settings(s);
    }

    /// 本帧的垂直视野（度）：设置里的视野乘上疾跑的放大系数。
    pub(super) fn fov(&self, sprint_scale: f32) -> f32 {
        self.vui.ui.ui.settings.fov * sprint_scale
    }

    /// 远裁剪面：比加载半径多留一截，视距拉远时远景不被裁掉。
    pub(super) fn far(&self) -> f32 {
        (self.game.view_distance() as f32 * 16. * 1.5).max(220.)
    }

    /// 记下这一帧的真实间隔，平滑成显示用的帧率。
    pub(super) fn note_frame(&mut self, dt: f32) {
        if dt > 0. {
            self.fps += (1. / dt - self.fps) * 0.1;
        }
    }

    /// 设置里开了“显示帧率”就把它交给 HUD。
    pub(super) fn show_fps(&self, hud: &mut HudInfo<'_>) {
        hud.show_fps = self.vui.ui.ui.settings.show_fps;
        hud.fps = self.fps;
    }
}

/// 开局的流式加载范围：视距取自已保存的设置，远处按距离合并成粗网格。
pub(super) fn view_config() -> StreamConfig {
    let settings = crate::storage::load_settings().0;
    let radius_h = settings.render_distance.max(2) as i32;
    StreamConfig {
        radius_h,
        lod: rings_for(radius_h, settings.detail_distance as i32),
        ..StreamConfig::default()
    }
}
