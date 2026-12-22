//! 什么时候值得生成、生成帧隔多久送出。只看真实帧到达的时刻，不碰显卡，也不等待。
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// 用最近这么多个间隔求平均。
const KEPT: usize = 10;
/// 至少攒够这么多个间隔才开始生成。
const ENOUGH: usize = 4;
/// 间隔超过它算卡顿，之前的间隔全部作废。
const HITCH: Duration = Duration::from_millis(100);
/// 平均间隔长过它（真实帧不足 50）就停止生成：两张真实帧差得太远，算出来的画面错得明显。
const TOO_SLOW: f64 = 1. / 50.;
/// 停止后，平均间隔短过它（真实帧超过 56）才恢复，免得在边界上来回跳。
/// 不设在 60 以上，否则限到 60 帧时永远恢复不了。
const FAST_ENOUGH: f64 = 1. / 56.;
/// 生成帧提前这么久送出：等待总会略微睡过头。
const EARLY: f64 = 0.0002;

/// 真实帧的节奏。
#[derive(Default)]
pub struct Pace {
    last: Option<Instant>,
    gaps: VecDeque<f64>,
    on: bool,
}

impl Pace {
    /// 记一张真实帧，返回这一帧要不要生成。`steady` 为假表示画面不连续（传送、换画质）。
    pub fn arrive(&mut self, now: Instant, steady: bool) -> bool {
        let gap = self.last.replace(now).map(|l| now - l);
        match gap {
            Some(gap) if steady && gap < HITCH => {
                if self.gaps.len() == KEPT {
                    self.gaps.pop_front();
                }
                self.gaps.push_back(gap.as_secs_f64());
            }
            _ => self.gaps.clear(),
        }
        let mean = self.mean();
        let limit = if self.on { TOO_SLOW } else { FAST_ENOUGH };
        // 刚断开时先不改开关，只是这几帧不生成。
        if self.gaps.len() < ENOUGH {
            return false;
        }
        self.on = mean <= limit;
        self.on
    }

    fn mean(&self) -> f64 {
        self.gaps.iter().sum::<f64>() / self.gaps.len().max(1) as f64
    }

    /// 真实帧送出后隔多久送生成帧。间隔不稳时略微提前，免得挤到下一张真实帧。
    pub fn half(&self) -> Option<Duration> {
        if self.gaps.len() < ENOUGH {
            return None;
        }
        let mean = self.mean();
        let spread = self.gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>();
        let spread = (spread / self.gaps.len() as f64).sqrt();
        let half = mean / 2. - spread * 0.1 - EARLY;
        Some(Duration::from_secs_f64(half.max(0.)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 按给定间隔（毫秒）送帧，返回每帧是否生成。
    fn run(pace: &mut Pace, now: &mut Instant, gaps: &[f64]) -> Vec<bool> {
        gaps.iter()
            .map(|ms| {
                *now += Duration::from_secs_f64(ms / 1000.);
                pace.arrive(*now, true)
            })
            .collect()
    }

    #[test]
    fn waits_for_a_steady_rate_then_aims_for_the_middle() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        let made = run(&mut p, &mut now, &[10.; 8]);
        assert_eq!(made, [false, false, false, false, true, true, true, true]);
        let half = p.half().unwrap().as_secs_f64() * 1000.;
        assert!((half - 4.8).abs() < 0.01, "{half}");
    }

    #[test]
    fn a_hitch_or_a_cut_starts_over() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        run(&mut p, &mut now, &[10.; 8]);
        assert_eq!(run(&mut p, &mut now, &[150., 10.]), [false, false]);
        assert!(p.half().is_none());
        assert!(run(&mut p, &mut now, &[10.; 4])[3]);
        assert!(!p.arrive(now + Duration::from_millis(10), false));
    }

    #[test]
    fn slow_frames_switch_it_off_with_some_slack() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        let last = |v: Vec<bool>| *v.last().unwrap();
        assert!(last(run(&mut p, &mut now, &[16.7; 20])), "60 帧要能开");
        assert!(
            last(run(&mut p, &mut now, &[19.; 20])),
            "略低于 56 帧仍开着"
        );
        assert!(!last(run(&mut p, &mut now, &[25.; 20])));
        assert!(
            !last(run(&mut p, &mut now, &[19.; 20])),
            "没回到 56 帧不恢复"
        );
        assert!(last(run(&mut p, &mut now, &[12.; 20])));
    }
}
