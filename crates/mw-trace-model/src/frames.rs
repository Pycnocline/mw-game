//! 按帧统计，和一帧为什么慢。

use crate::Timeline;
use std::collections::BTreeMap;
use std::ops::Range;

/// 一帧。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameSpan {
    /// 帧号。
    pub number: u64,
    /// 起点，纳秒。
    pub start: u64,
    /// 终点，纳秒。
    pub end: u64,
    /// 其中主动等待的部分，纳秒：限帧、窗口失焦或看不见。
    pub idle: u64,
}

impl FrameSpan {
    /// 干活用掉的时间，毫秒。判断快慢看它，等待不算慢。
    pub fn busy_ms(&self) -> f64 {
        (self.end - self.start).saturating_sub(self.idle) as f64 / 1e6
    }

    /// 帧时间，毫秒。
    pub fn ms(&self) -> f64 {
        (self.end - self.start) as f64 / 1e6
    }
}

/// 一个位置在一段时间里的合计，所有线程相加。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SiteStats {
    /// 打点位置。
    pub site: u32,
    /// 起点落在范围内的次数。
    pub count: u64,
    /// 含内层的总耗时，纳秒，只算范围内的部分。
    pub total: u64,
    /// 自身耗时，纳秒，只算范围内的部分。
    pub own: u64,
    /// 最长的一次，纳秒。
    pub max: u64,
}

/// 一帧里比平常多花时间的一处。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blame {
    /// 所在泳道，[`Timeline::lanes`] 的下标。
    pub lane: usize,
    /// 打点位置。
    pub site: u32,
    /// 这一帧的自身耗时，毫秒。
    pub ms: f64,
    /// 各帧的中位数，毫秒。
    pub usual: f64,
}

pub(crate) fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 0 {
        (values[mid - 1] + values[mid]) / 2.
    } else {
        values[mid]
    }
}

/// 算出每一帧里等待合计多久。两种等待可能重叠，同一时刻只算一次。`frames` 已按时间排好。
pub(crate) fn mark_idle(frames: &mut [FrameSpan], mut waits: Vec<Range<u64>>) {
    waits.sort_by_key(|w| w.start);
    waits.dedup_by(|next, kept| {
        let joined = next.start <= kept.end;
        if joined {
            kept.end = kept.end.max(next.end);
        }
        joined
    });
    let mut first = 0;
    for f in frames {
        while waits.get(first).is_some_and(|w| w.end <= f.start) {
            first += 1;
        }
        let inside = waits[first..].iter().take_while(|w| w.start < f.end);
        let clip = |w: &Range<u64>| w.end.min(f.end).saturating_sub(w.start.max(f.start));
        f.idle = inside.map(clip).sum();
    }
}

impl Timeline {
    /// 一段时间内各位置的合计，自身耗时多的在前。
    pub fn stats(&self, range: Range<u64>) -> Vec<SiteStats> {
        let mut sums: BTreeMap<u32, SiteStats> = BTreeMap::new();
        let clip = |a: u64, b: u64| b.min(range.end).saturating_sub(a.max(range.start));
        for lane in &self.lanes {
            for b in lane.visible(range.clone()) {
                let s = sums.entry(b.site).or_default();
                s.count += u64::from(range.contains(&b.start));
                s.total += clip(b.start, b.end);
                s.max = s.max.max(b.end - b.start);
            }
            for p in &lane.slices {
                let own = clip(p.start, p.end);
                if own > 0 {
                    sums.entry(p.site).or_default().own += own;
                }
            }
        }
        let named = sums.into_iter().map(|(site, s)| SiteStats { site, ..s });
        let mut out: Vec<_> = named.collect();
        out.sort_by_key(|s| std::cmp::Reverse((s.own, s.total)));
        out
    }

    /// 一条泳道里各位置在每一帧的自身耗时，毫秒。没出现的帧为 0。
    pub(crate) fn per_frame(&self, lane: usize) -> BTreeMap<u32, Vec<f64>> {
        let mut out: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
        let mut first = 0;
        for p in &self.lanes[lane].slices {
            // 片段和帧都按时间排列，指针只前进。
            while self.frames.get(first).is_some_and(|f| f.end <= p.start) {
                first += 1;
            }
            let rest = self.frames.iter().enumerate().skip(first);
            for (i, f) in rest.take_while(|(_, f)| f.start < p.end) {
                let ns = p.end.min(f.end).saturating_sub(p.start.max(f.start));
                let row = out
                    .entry(p.site)
                    .or_insert_with(|| vec![0.; self.frames.len()]);
                row[i] += ns as f64 / 1e6;
            }
        }
        out
    }

    /// 第 `frame` 帧里每一处的自身耗时与平常相比，多得最多的在前。
    /// 后台线程本来就和帧并行，多花的时间不一定拖慢这一帧，要看泳道判断。
    pub fn blame(&self, frame: usize) -> Vec<Blame> {
        let mut out = Vec::new();
        for lane in 0..self.lanes.len() {
            for (site, mut row) in self.per_frame(lane) {
                let Some(&ms) = row.get(frame) else {
                    continue;
                };
                let usual = median(&mut row);
                if ms > usual {
                    out.push(Blame {
                        lane,
                        site,
                        ms,
                        usual,
                    });
                }
            }
        }
        out.sort_by(|a, b| (b.ms - b.usual).total_cmp(&(a.ms - a.usual)));
        out
    }

    /// 干活最久的几帧，返回 [`Timeline::frames`] 的下标。
    pub fn slowest(&self, count: usize) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.frames.len()).collect();
        order.sort_by_key(|&i| {
            let f = &self.frames[i];
            std::cmp::Reverse((f.end - f.start).saturating_sub(f.idle))
        });
        order.truncate(count);
        order
    }
}
