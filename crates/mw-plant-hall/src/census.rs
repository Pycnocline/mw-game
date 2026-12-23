//! 汇总厂房能力点。

use mw_world::{coord, BlockPos};
use std::collections::BTreeMap;

use mw_enclosure::{Interior, Run};

/// 过滤器等级，从低到高。下标加一即等级。
pub const FILTER_GRADES: [u8; 3] = [95, 99, 100];

/// 厂房条件里可声明的能力。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    /// 过滤风量，参数为过滤器等级 1 至 3；一点风量净化一格内部空间。
    Filter(u8),
    /// 排风。
    Exhaust,
    /// 废气处理。
    Scrubbing,
    /// 恒温。
    Climate,
    /// 防静电地板。
    Antistatic,
    /// 压差。
    Pressure,
    /// 防爆。
    BlastProof,
}

/// 一间厂房现有的能力点。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Points(BTreeMap<Capability, u64>);

impl Points {
    /// 累加能力点。
    pub fn add(&mut self, capability: Capability, amount: u64) {
        *self.0.entry(capability).or_default() += amount;
    }

    /// 某项能力的点数。
    pub fn get(&self, capability: Capability) -> u64 {
        self.0.get(&capability).copied().unwrap_or(0)
    }

    /// 某等级及以上过滤器的风量合计。
    pub fn airflow(&self, grade: u8) -> u64 {
        (grade..=3).map(|g| self.get(Capability::Filter(g))).sum()
    }
}

/// 清点一间厂房要看的格：全部内部格，加上紧贴内部的外壳格。可以分几刻看完。
#[derive(Clone, Debug)]
pub struct Census {
    runs: Vec<Run>,
    next: usize,
}

impl Census {
    /// 从头清点 `interior`。
    pub fn new(interior: &Interior) -> Self {
        Self {
            runs: interior.runs().collect(),
            next: 0,
        }
    }

    /// 看大约 `budget` 格，返回实际看了几格；`interior` 须与开始时是同一份。
    /// 外壳格挨着几个内部格就会报几次，由调用方按坐标去重。
    pub fn step(
        &mut self,
        interior: &Interior,
        budget: u64,
        mut visit: impl FnMut(BlockPos),
    ) -> u64 {
        const SIDES: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
        let mut seen = 0;
        let mut look = |x, y, z| {
            seen += 1;
            visit(BlockPos::new(x, y, z));
            seen
        };
        while let Some(&Run { x, z, lo, hi }) = self.runs.get(self.next) {
            self.next += 1;
            let mut spent = 0;
            for y in lo - 1..=hi + 1 {
                spent = look(x, y, z);
            }
            for [dx, dz] in SIDES {
                let (x, z) = (x + coord(dx), z + coord(dz));
                let mut y = lo;
                for &(from, to) in interior.column(x, z) {
                    for y in y..from.min(hi + 1) {
                        spent = look(x, y, z);
                    }
                    y = y.max(to + 1);
                }
                for y in y..=hi {
                    spent = look(x, y, z);
                }
            }
            if spent >= budget {
                break;
            }
        }
        seen
    }

    /// 是否已经全部看完。
    pub fn done(&self) -> bool {
        self.next == self.runs.len()
    }
}

/// 一次清点完，汇总能力点。每格只计一次。
///
/// `provides` 返回该坐标方块提供的能力与点数；没有则返回 `None`。
pub fn census(
    interior: &Interior,
    mut provides: impl FnMut(BlockPos) -> Option<(Capability, u64)>,
) -> Points {
    let mut found = BTreeMap::new();
    Census::new(interior).step(interior, u64::MAX, |pos| {
        if let Some(power) = provides(pos) {
            found.insert(pos, power);
        }
    });
    found.into_values().collect()
}

impl FromIterator<(Capability, u64)> for Points {
    fn from_iter<I: IntoIterator<Item = (Capability, u64)>>(from: I) -> Self {
        let mut points = Self::default();
        for (capability, amount) in from {
            points.add(capability, amount);
        }
        points
    }
}
