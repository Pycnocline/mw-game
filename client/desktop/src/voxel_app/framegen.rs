//! 插帧的装配：按开关装卸生成器，统计每秒的真实帧和送出帧。

use super::shaders::report;
use super::Play;
use mw_graphics::framegen::{Extrapolator, Presented};
use mw_graphics::Renderer;
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// 帧率多久更新一次。
const WINDOW: Duration = Duration::from_millis(500);

/// 一段时间里的计数差，换算成每秒几帧。
#[derive(Default)]
struct Rate {
    from: Option<(Instant, Presented)>,
    shown: Option<[f32; 2]>,
}

impl Rate {
    /// 记下当前计数，返回每秒的真实帧和送出帧；还没攒够时间时沿用上一次的。
    fn sample(&mut self, now: Instant, count: Presented) -> Option<[f32; 2]> {
        match self.from {
            // 计数变小说明重新装过。
            Some((at, was)) if count.real >= was.real => {
                let span = now - at;
                if span >= WINDOW {
                    let rate = |a: u64, b: u64| (a - b) as f32 / span.as_secs_f32();
                    let real = rate(count.real, was.real);
                    let made = rate(count.generated, was.generated);
                    self.shown = Some([real, real + made]);
                    self.from = Some((now, count));
                }
            }
            _ => {
                self.from = Some((now, count));
                self.shown = None;
            }
        }
        self.shown
    }
}

thread_local! {
    static RATE: RefCell<Rate> = RefCell::default();
}

/// 按开关装上或撤掉插帧。已经装着就不动，免得改别的画质选项时画面断一下。
fn apply(on: bool, gpu: &mut Renderer) -> Result<(), String> {
    if !on {
        gpu.remove_frame_generator();
        return Ok(());
    }
    if gpu.generating() {
        return Ok(());
    }
    gpu.set_frame_generator(|device| Box::new(Extrapolator::new(device)))
}

impl Play {
    /// 按设置装上或撤掉插帧。
    pub(super) fn apply_generation(&mut self) {
        let on = self.vui.ui.ui.settings.upscale.generating();
        if let Err(why) = apply(on, &mut self.gpu) {
            self.stop_generating(&why);
        }
    }

    /// 插帧中途出错时关掉。
    pub(super) fn watch_generation(&mut self) {
        if !self.vui.ui.ui.settings.upscale.generating() {
            return;
        }
        if let Some(why) = self.gpu.frame_generation_problem().map(str::to_owned) {
            self.stop_generating(&why);
        }
    }

    /// 插帧用不了：关掉设置并告诉玩家，超分不动。
    fn stop_generating(&mut self, why: &str) {
        report(why);
        self.gpu.remove_frame_generator();
        self.vui.ui.ui.settings.upscale.generate = false;
        self.save_settings_now();
        self.set_notice(mw_ui::i18n::tr("desk.framegen.failed"));
    }
}

/// 在 F3 的 `line` 后面接上每秒的真实帧和送出帧。没开插帧时原样返回。
pub(super) fn after(line: String, gpu: &Renderer) -> String {
    match sent(gpu) {
        Some(sent) => format!("{line} · {sent}"),
        None => line,
    }
}

fn sent(gpu: &Renderer) -> Option<String> {
    let count = gpu.presented()?;
    let [real, sent] = RATE.with_borrow_mut(|r| r.sample(Instant::now(), count))?;
    Some(mw_ui::i18n::tr_args(
        "desk.hud.dbg_framegen",
        &[
            ("real", &format!("{real:.0}")),
            ("sent", &format!("{sent:.0}")),
        ],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_come_from_the_difference_and_restart_with_the_counter() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let count = |real, generated| Presented { real, generated };
        let mut r = Rate::default();
        assert_eq!(r.sample(at(0), count(100, 40)), None);
        assert_eq!(r.sample(at(100), count(106, 46)), None);
        assert_eq!(r.sample(at(500), count(130, 65)), Some([60., 110.]));
        assert_eq!(r.sample(at(600), count(136, 71)), Some([60., 110.]));
        assert_eq!(r.sample(at(700), count(2, 0)), None, "重新装过");
    }
}
