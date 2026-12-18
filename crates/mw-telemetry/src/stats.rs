//! 帧时间统计：平均、分位数、1% 低帧和卡顿。

use serde_json::{json, Value};

/// 一批帧时间（微秒）的汇总。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameStats {
    pub count: usize,
    pub avg_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub fps: f64,
    /// 最慢 1% 帧的平均帧率。
    pub low1_fps: f64,
    pub stddev_ms: f64,
}

/// 已排序序列的分位数（最近排名法）。
pub fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (p / 100.0 * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

impl FrameStats {
    pub fn from_micros(samples: &[u64]) -> Self {
        if samples.is_empty() {
            return Self::default();
        }
        let mut sorted = samples.to_vec();
        sorted.sort_unstable();
        let n = sorted.len();
        let total: u64 = sorted.iter().sum();
        let avg = total as f64 / n as f64;
        let var = sorted
            .iter()
            .map(|&v| (v as f64 - avg).powi(2))
            .sum::<f64>()
            / n as f64;
        let worst = (n / 100).max(1);
        let worst_avg = sorted[n - worst..].iter().sum::<u64>() as f64 / worst as f64;
        let ms = |us: f64| us / 1000.0;
        let fps = |us: f64| if us > 0.0 { 1e6 / us } else { 0.0 };
        Self {
            count: n,
            avg_ms: ms(avg),
            min_ms: ms(sorted[0] as f64),
            max_ms: ms(sorted[n - 1] as f64),
            p50_ms: ms(percentile(&sorted, 50.0) as f64),
            p95_ms: ms(percentile(&sorted, 95.0) as f64),
            p99_ms: ms(percentile(&sorted, 99.0) as f64),
            fps: fps(avg),
            low1_fps: fps(worst_avg),
            stddev_ms: ms(var.sqrt()),
        }
    }

    pub fn to_json(&self) -> Value {
        let r = |v: f64| (v * 1000.0).round() / 1000.0;
        json!({
            "frames": self.count, "fps": r(self.fps), "low1_fps": r(self.low1_fps),
            "avg_ms": r(self.avg_ms), "min_ms": r(self.min_ms), "max_ms": r(self.max_ms),
            "p50_ms": r(self.p50_ms), "p95_ms": r(self.p95_ms), "p99_ms": r(self.p99_ms),
            "stddev_ms": r(self.stddev_ms),
        })
    }
}
