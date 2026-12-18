//! 体素局的出帧节奏：垂直同步和帧率上限。

use super::Play;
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
        let vsync = self.vui.ui.ui.settings.vsync;
        self.present = self.gpu.set_vsync(vsync);
    }
}
