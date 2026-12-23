//! 本机走到第几步：比服务端早一点，早到按键送达时刚好赶上用。
use std::collections::VecDeque;

/// 希望按键比用到的那一步早几步送到。
const SPARE: f64 = 2.0;
/// 按最近多少步里送到的情况来定。
const WINDOW: f64 = 150.0;
/// 开着的时候每步最多快慢这么多，看不出来。
const DRIFT: f64 = 0.06;
/// 线路突然变了，差得多时最多快慢这么多。
const RUSH: f64 = 0.25;
/// 一份最多让人提前这么多步：偶尔一份卡了几秒，不该整个跟着它走。
const TRUSTED: i64 = 60;
/// 晚了这么多步就直接跳过去。
const LATE: f64 = 180.0;

pub(super) struct Clock {
    /// 本机过了多少步的时间。
    local: f64,
    /// 本机时间加上它就是步号。
    pub offset: f64,
    needs: VecDeque<(f64, f64)>,
}

impl Clock {
    pub fn new(step: f64) -> Self {
        Self {
            local: 0.0,
            offset: step,
            needs: VecDeque::new(),
        }
    }

    pub fn now(&self) -> f64 {
        self.local + self.offset
    }

    /// 服务端说某一份按键早到了 `early` 步，报的时候的 `offset` 也给出来。
    pub fn learn(&mut self, offset: f64, early: i64) {
        self.needs
            .push_back((self.local, offset + SPARE - early.max(-TRUSTED) as f64));
    }

    /// 过去 `steps` 步的时间。停着没人动时 `free`，可以放开调。
    pub fn tick(&mut self, steps: f64, free: bool) {
        self.local += steps;
        while self
            .needs
            .front()
            .is_some_and(|(at, _)| at + WINDOW < self.local)
        {
            self.needs.pop_front();
        }
        let gap = self.need().map_or(0.0, |n| n - self.offset);
        self.offset += if gap > LATE || free && gap > 0.0 {
            gap
        } else if free {
            gap.max(-steps)
        } else {
            let most = steps * (gap.abs() * 0.005).clamp(DRIFT, RUSH);
            gap.clamp(-most, most)
        };
    }

    /// 除去偶尔几份特别慢的，其余都赶得上。
    fn need(&self) -> Option<f64> {
        let mut all: Vec<f64> = self.needs.iter().map(|(_, n)| *n).collect();
        all.sort_by(f64::total_cmp);
        let skip = match all.len() {
            0..=3 => 0,
            4..=19 => 1,
            n => n / 20 + 1,
        };
        all.iter().rev().nth(skip).copied()
    }
}
