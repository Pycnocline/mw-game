//! 随时间变化的数值，如显存和区块数：整段曲线，以及从头到尾涨跌了多少。

use mw_trace::{Kind, Record, SiteInfo, Thread};
use std::collections::BTreeMap;

/// 一个数值的全部取样，按时间排列，至少一个点。
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    /// 打点位置，[`Timeline::sites`](crate::Timeline::sites) 的下标。
    pub site: u32,
    /// 时刻（纳秒）和数值。
    pub points: Vec<(u64, f64)>,
}

/// 相邻两次取样之间的一次变化。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// 变化之后那次取样的时刻，纳秒。
    pub at: u64,
    /// 涨了多少，跌为负。
    pub by: f64,
}

impl Series {
    pub(crate) fn all(threads: &[Thread], sites: &[SiteInfo]) -> Vec<Self> {
        let mut found: BTreeMap<(&str, u32), Vec<(u64, f64)>> = BTreeMap::new();
        let plots = |r: &&Record| r.kind == Kind::Plot;
        for r in threads.iter().flat_map(|t| &t.records).filter(plots) {
            let value = f64::from_bits(r.arg);
            let name = sites.get(r.site as usize).map_or("", |s| &s.name);
            if value.is_finite() {
                let points = found.entry((name, r.site)).or_default();
                points.push((r.start, value));
            }
        }
        let series = found.into_iter().map(|((_, site), mut points)| {
            points.sort_by_key(|p| p.0);
            Self { site, points }
        });
        series.collect()
    }

    /// 最后一次的值。
    pub fn last(&self) -> f64 {
        self.points.last().map_or(0., |p| p.1)
    }

    /// 最后一次比第一次多了多少。
    pub fn change(&self) -> f64 {
        self.last() - self.points.first().map_or(0., |p| p.1)
    }

    /// 最小值和最大值。
    pub fn ends(&self) -> (f64, f64) {
        let start = (f64::INFINITY, f64::NEG_INFINITY);
        let widen = |a: (f64, f64), p: &(u64, f64)| (a.0.min(p.1), a.1.max(p.1));
        self.points.iter().fold(start, widen)
    }

    /// 一次涨得最多的地方；从没涨过时为 `None`。
    pub fn biggest_rise(&self) -> Option<Step> {
        let steps = self.points.windows(2).map(|w| Step {
            at: w[1].0,
            by: w[1].1 - w[0].1,
        });
        let rises = steps.filter(|s| s.by > 0.);
        // 一样大时取最早的。
        rises.reduce(|a, b| if b.by > a.by { b } else { a })
    }

    /// `at` 时刻的值：那之前最近的一次取样，没有就取第一次。
    pub fn value_at(&self, at: u64) -> f64 {
        let k = self.points.partition_point(|p| p.0 <= at);
        self.points.get(k.saturating_sub(1)).map_or(0., |p| p.1)
    }
}
