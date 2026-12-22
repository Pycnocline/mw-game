//! 把绘制步骤写进时间线录制：处理器录制每一步花的时间，和显卡执行每一步的时间。
//!
//! 显卡和处理器各走各的时钟，图形库也不给对照。这里用一条事实对齐：显卡开始执行必然晚于提交。
//! 取最近几百帧里两者挨得最近的一帧当基准，所以显卡轨道的位置是估计值，可能偏早，
//! 偏差不超过最闲那一帧的排队时间；每一步的长短是准的。

use mw_trace::{Site, Track};
use std::time::Instant;

/// 每隔这么多帧换一次基准，跟上两个时钟的漂移。
const WINDOW: u32 = 256;

/// 显卡时间加上多少纳秒等于录制用的时间。
#[derive(Default)]
struct Align {
    /// 上一段和这一段里最大的差；提交总不晚于开始执行，所以差越大越接近真值。
    best: [Option<i64>; 2],
    seen: u32,
}

impl Align {
    /// 收下一帧：何时提交、显卡何时开始。返回现在的差。
    fn add(&mut self, sent: u64, began: u64) -> i64 {
        if self.seen == WINDOW {
            self.best = [self.best[1], None];
            self.seen = 0;
        }
        self.seen += 1;
        let gap = sent as i64 - began as i64;
        let now = self.best[1].map_or(gap, |b| b.max(gap));
        self.best[1] = Some(now);
        self.best[0].map_or(now, |b| b.max(now))
    }
}

pub(super) struct Timeline {
    track: Track,
    align: Align,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            track: Track::new("显卡"),
            align: Align::default(),
        }
    }
}

impl Timeline {
    /// 写下显卡的一帧。`stamps` 是显卡的原始刻度，`names[i]` 在第 `i` 与 `i + 1` 个之间。
    pub(super) fn gpu(&mut self, names: &[&'static str], stamps: &[u64], period: f32, sent: u64) {
        if !mw_trace::recording() || sent == 0 {
            return;
        }
        let Some(stamps) = stamps.get(..=names.len()) else {
            return;
        };
        // 开机久了刻度很大，用双精度乘会丢掉几百纳秒，对显示没有影响。
        let ns: Vec<u64> = stamps
            .iter()
            .map(|&t| (t as f64 * f64::from(period)) as u64)
            .collect();
        // 刻度倒退说明显卡换了时钟，这一帧没有意义。
        if ns.windows(2).any(|w| w[1] < w[0]) {
            return;
        }
        let shift = self.align.add(sent, ns[0]);
        let at = |t: u64| t.saturating_add_signed(shift);
        for (&name, w) in names.iter().zip(ns.windows(2)) {
            if w[1] > w[0] {
                self.track.push(Site::named(name), at(w[0]), at(w[1]));
            }
        }
        let whole = Site::named("显卡一帧");
        self.track.push(whole, at(ns[0]), at(ns[names.len()]));
    }
}

/// 处理器录制各步骤的掐表。没在录制时不读时钟。
#[derive(Default)]
pub(super) struct Laps(Option<Instant>);

impl Laps {
    pub(super) fn start(&mut self) {
        self.0 = mw_trace::recording().then(Instant::now);
    }

    /// 上一步到现在的时间归 `name`。
    pub(super) fn lap(&mut self, name: &'static str) {
        if let Some(from) = self.0 {
            let now = Instant::now();
            mw_trace::past(name, from, now);
            self.0 = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tightest_frame_sets_the_offset_and_old_ones_expire() {
        let mut a = Align::default();
        // 真实的差是 1000；三帧分别排队 300、20、500 纳秒后才开始。
        assert_eq!(a.add(5_000, 4_300), 700);
        assert_eq!(a.add(6_000, 5_020), 980);
        assert_eq!(a.add(7_000, 6_500), 980, "忙的帧不改变基准");
        // 显卡时钟变快，差缩小到 400：旧基准最多再用两段。
        for i in 0..u64::from(2 * WINDOW) {
            a.add(10_000 + i, 9_600 + i);
        }
        assert_eq!(a.add(20_000, 19_600), 400);
    }
}
