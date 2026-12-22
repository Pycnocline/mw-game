//! 一条泳道：从平铺的记录还原嵌套，再摊成互不重叠的片段。

use mw_trace::{Kind, Record, Thread};
use std::ops::Range;

/// 时间线上的一条。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    /// 起点，纳秒。
    pub start: u64,
    /// 终点，纳秒。
    pub end: u64,
    /// 打点位置。
    pub site: u32,
    /// 嵌套深度，最外层为 0。
    pub depth: u16,
    /// 附带的数字。
    pub arg: u64,
    /// 自身耗时，纳秒。
    pub own: u64,
}

/// 一个随时间变化的数值。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    /// 记录的时刻，纳秒。
    pub at: u64,
    /// 打点位置。
    pub site: u32,
    /// 数值。
    pub value: f64,
}

/// 某一小段时间归哪个位置，互不重叠。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slice {
    pub start: u64,
    pub end: u64,
    pub site: u32,
}

/// 一条泳道。
#[derive(Clone, Debug, Default)]
pub struct Lane {
    /// 线程名。
    pub name: String,
    /// 按起点排列，同起点的外层在前。
    pub bars: Vec<Bar>,
    /// 按时间排列。
    pub plots: Vec<Plot>,
    /// 最多嵌套几层。
    pub depth: u16,
    pub(crate) slices: Vec<Slice>,
}

impl Lane {
    pub(crate) fn new(t: &Thread) -> Self {
        let zones = t.records.iter().filter(|r| r.kind == Kind::Zone);
        let mut zones: Vec<&Record> = zones.collect();
        zones.sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
        let plots = t.records.iter().filter(|r| r.kind == Kind::Plot);
        let mut lane = Self {
            name: t.name.clone(),
            plots: plots
                .map(|r| Plot {
                    at: r.start,
                    site: r.site,
                    value: f64::from_bits(r.arg),
                })
                .collect(),
            ..Self::default()
        };
        lane.plots.sort_by_key(|p| p.at);
        // 正开着的各层，存下标。
        let mut open: Vec<usize> = Vec::new();
        let mut cursor = 0;
        for r in zones {
            lane.close(&mut open, &mut cursor, r.start);
            let depth = open.len().min(usize::from(u16::MAX)) as u16;
            lane.depth = lane.depth.max(depth + 1);
            open.push(lane.bars.len());
            lane.bars.push(Bar {
                start: r.start,
                end: r.end,
                site: r.site,
                depth,
                arg: r.arg,
                own: 0,
            });
        }
        lane.close(&mut open, &mut cursor, u64::MAX);
        lane
    }

    /// 时间推进到 `now`：经过的时间记给最里层，已经结束的层弹出。
    fn close(&mut self, open: &mut Vec<usize>, cursor: &mut u64, now: u64) {
        while let Some(&top) = open.last() {
            let bar = &mut self.bars[top];
            let end = bar.end.min(now);
            let start = (*cursor).max(bar.start);
            if end > start {
                bar.own += end - start;
                self.slices.push(Slice {
                    start,
                    end,
                    site: bar.site,
                });
                *cursor = end;
            }
            if bar.end > now {
                break;
            }
            open.pop();
        }
        if now != u64::MAX {
            *cursor = (*cursor).max(now);
        }
    }

    /// 与 `range` 相交的条，给画图用。
    pub fn visible(&self, range: Range<u64>) -> impl Iterator<Item = &Bar> {
        let last = self.bars.partition_point(|b| b.start < range.end);
        self.bars[..last]
            .iter()
            .filter(move |b| b.end > range.start)
    }
}
