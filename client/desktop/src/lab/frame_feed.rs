//! 插帧实验的装配：按开关装卸生成器，统计每秒的真实帧和送出帧。

use mw_graphics::framegen::Presented;
use mw_graphics::Renderer;
use mw_lab_framegen::Extrapolator;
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

/// 按开关装上或撤掉插帧。已经装着就不动，免得换别的实验时画面断一下。
pub fn apply(on: bool, gpu: &mut Renderer) -> Result<(), String> {
    if !on {
        gpu.remove_frame_generator();
        return Ok(());
    }
    if gpu.generating() {
        return Ok(());
    }
    gpu.set_frame_generator(|device| Box::new(Extrapolator::new(device)))
}

/// F3 里的一段：每秒的真实帧和送出帧。没开插帧时为 `None`。
pub fn line(gpu: &Renderer) -> Option<String> {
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
