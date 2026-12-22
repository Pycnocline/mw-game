//! 采样的汇总。所有数字都是毫秒。

/// 一帧。
#[derive(Clone, Debug, Default)]
pub(super) struct Sample {
    /// 处理器录制并提交这一帧的耗时。
    pub cpu_ms: f32,
    /// 显卡整帧；测不到时为 `None`。
    pub gpu_ms: Option<f32>,
    pub passes: Vec<(&'static str, f32)>,
    /// 这一帧重画了阴影图。
    pub redrew_shadow: bool,
}

/// 整帧与处理器两列的名字，和绘制步骤的名字放在一起用。
pub(super) const FRAME: &str = "frame";
pub(super) const CPU: &str = "cpu";

impl Sample {
    pub fn value(&self, column: &str) -> Option<f32> {
        match column {
            FRAME => self.gpu_ms,
            CPU => Some(self.cpu_ms),
            // 能分段计时、但这一帧没做这一步，就是没花时间。
            _ if self.passes.is_empty() => None,
            _ => Some(self.pass(column).unwrap_or(0.)),
        }
    }

    fn pass(&self, name: &str) -> Option<f32> {
        let found = self.passes.iter().find(|(n, _)| *n == name);
        found.map(|(_, ms)| *ms)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Summary {
    pub mean: f32,
    pub p50: f32,
    pub p95: f32,
    pub p99: f32,
    pub max: f32,
}

/// 最近秩分位数，`sorted` 从小到大。
fn percentile(sorted: &[f32], p: f32) -> f32 {
    let rank = (p * sorted.len() as f32).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// 没有数据时为 `None`。
pub(super) fn summary(mut values: Vec<f32>) -> Option<Summary> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f32::total_cmp);
    Some(Summary {
        mean: values.iter().sum::<f32>() / values.len() as f32,
        p50: percentile(&values, 0.5),
        p95: percentile(&values, 0.95),
        p99: percentile(&values, 0.99),
        max: values[values.len() - 1],
    })
}

/// 每遍的中位数。同一遍里前后几帧的差不能代表两次运行的差，所以不拆开充数。
pub(super) fn blocks(rounds: &[Vec<Sample>], column: &str) -> Vec<f32> {
    let median = |round: &Vec<Sample>| {
        let v = round.iter().filter_map(|s| s.value(column)).collect();
        summary(v).map(|s| s.p50)
    };
    rounds.iter().filter_map(median).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ms: f32) -> Sample {
        Sample {
            cpu_ms: ms,
            gpu_ms: None,
            passes: vec![("sky", ms * 2.)],
            redrew_shadow: false,
        }
    }

    #[test]
    fn percentiles_use_nearest_rank_and_keep_the_spike() {
        let mut v = vec![1.; 99];
        v.push(9.);
        let s = summary(v).unwrap();
        assert_eq!((s.p50, s.p99, s.max), (1., 1., 9.));
        assert_eq!(summary(vec![4., 1., 3., 2.]).unwrap().p50, 2.);
        assert_eq!(summary(Vec::new()), None);
    }

    #[test]
    fn a_step_that_did_not_run_is_zero_but_no_timer_is_missing() {
        assert_eq!(sample(1.).value("sky"), Some(2.));
        assert_eq!(sample(1.).value("clouds"), Some(0.));
        assert_eq!(sample(1.).value(FRAME), None);
        assert_eq!(Sample::default().value("sky"), None);
    }

    #[test]
    fn each_round_gives_one_median() {
        let run = |r: std::ops::Range<u8>| r.map(|i| sample(f32::from(i))).collect::<Vec<_>>();
        assert_eq!(blocks(&[run(0..8)], CPU), [3.]);
        assert_eq!(blocks(&[run(0..3), run(3..6)], CPU), [1., 4.]);
    }
}
