//! 什么时候值得生成、生成帧隔多久送出。只看真实帧到达的时刻，不碰显卡，也不等待。
use super::{Mode, State};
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
/// 开了不到这么久就停，算这台机器撑不住：垂直同步下多送的画面会占掉真实帧的位置，
/// 真实帧掉一半，停下后又回满，不拦就会反复开关。
const SHORT: Duration = Duration::from_secs(5);
/// 撑不住后先等这么久再试，每再失败一次翻倍。
const RETRY: (Duration, Duration) = (Duration::from_secs(10), Duration::from_secs(600));
/// 生成帧提前这么久送出：等待总会略微睡过头。
const EARLY: f64 = 0.0002;

/// 真实帧的节奏。
#[derive(Default)]
pub struct Pace {
    last: Option<Instant>,
    gaps: VecDeque<f64>,
    on: bool,
    /// 这一次是什么时候打开的。
    since: Option<Instant>,
    /// 到这个时刻之前不再打开，以及下次失败后要等多久。
    retry: Option<(Instant, Duration)>,
    pub mode: Mode,
    state: State,
}

impl Pace {
    /// 记一张真实帧，返回这一帧要不要生成。`steady` 为假表示画面不连续（传送、换画质）。
    pub fn arrive(&mut self, now: Instant, steady: bool) -> bool {
        self.state = self.judge(now, steady);
        self.state == State::Running
    }

    /// 最近一张真实帧的判断。
    pub fn state(&self) -> State {
        self.state
    }

    fn judge(&mut self, now: Instant, steady: bool) -> State {
        let gap = self.last.replace(now).map(|l| now - l);
        match gap {
            Some(gap) if steady && (gap < HITCH || self.mode == Mode::Always) => {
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
        if self.mode == Mode::Paused {
            // 叫停不算撑不住，恢复时马上能开。
            (self.on, self.since) = (false, None);
            return State::Paused;
        }
        if self.gaps.len() < ENOUGH {
            return State::Starting;
        }
        if self.mode == Mode::Always {
            return State::Running;
        }
        let fast = mean <= limit;
        self.switch(now, fast);
        match (self.on, fast) {
            (true, _) => State::Running,
            (false, true) => State::Struggling,
            (false, false) => State::Slow,
        }
    }

    fn switch(&mut self, now: Instant, want: bool) {
        match (self.on, want) {
            (false, true) => {
                if self.retry.is_some_and(|(until, _)| now < until) {
                    return;
                }
                self.since = Some(now);
            }
            (true, false) => {
                let short = self.since.is_some_and(|at| now - at < SHORT);
                self.retry = short.then(|| {
                    let wait = self.retry.map_or(RETRY.0, |(_, next)| next);
                    (now + wait, (wait * 2).min(RETRY.1))
                });
            }
            _ => return,
        }
        self.on = want;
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
        assert!(last(run(&mut p, &mut now, &[16.7; 400])), "60 帧要能开");
        assert!(
            last(run(&mut p, &mut now, &[19.; 20])),
            "略低于 56 帧仍开着"
        );
        assert!(!last(run(&mut p, &mut now, &[25.; 20])));
        assert_eq!(p.state(), State::Slow);
        assert!(
            !last(run(&mut p, &mut now, &[19.; 20])),
            "没回到 56 帧不恢复"
        );
        assert!(last(run(&mut p, &mut now, &[12.; 20])));
    }

    #[test]
    fn a_check_can_ask_for_every_frame_however_slow() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        p.mode = Mode::Always;
        let made = run(&mut p, &mut now, &[120.; 8]);
        assert_eq!(made[4..], [true; 4]);
        assert!(p.half().is_some());
    }

    #[test]
    fn a_pause_resumes_at_once() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        run(&mut p, &mut now, &[10.; 8]);
        p.mode = Mode::Paused;
        assert_eq!(run(&mut p, &mut now, &[10.; 8]), [false; 8]);
        assert_eq!(p.state(), State::Paused);
        p.mode = Mode::Auto;
        assert_eq!(run(&mut p, &mut now, &[10.; 2]), [true; 2], "不当成撑不住");
    }

    #[test]
    fn giving_up_quickly_waits_longer_each_time() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        let mut waits = Vec::new();
        for _ in 0..3 {
            // 60 赫兹垂直同步：一打开真实帧就减半。
            while !p.arrive(now, true) {
                now += Duration::from_micros(16_667);
            }
            run(&mut p, &mut now, &[33.3; 20]);
            let stopped = now;
            run(&mut p, &mut now, &[16.667; 20]);
            assert_eq!(p.state(), State::Struggling);
            while !p.arrive(now, true) {
                now += Duration::from_micros(16_667);
            }
            waits.push((now - stopped).as_secs());
            run(&mut p, &mut now, &[33.3; 20]);
        }
        assert!(waits.windows(2).all(|w| w[1] > w[0]), "{waits:?}");
        assert!(waits[0] >= 9, "{waits:?}");
    }
}
