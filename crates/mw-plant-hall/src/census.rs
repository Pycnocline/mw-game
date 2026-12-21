//! 汇总厂房能力点。

use std::collections::{BTreeMap, BTreeSet};

use mw_enclosure::Interior;
use mw_world::BlockPos;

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

/// 遍历内部格与紧贴内部的外壳格，汇总它们提供的能力点。每格只计一次。
///
/// `provides` 返回该坐标方块提供的能力与点数；没有则返回 `None`。
pub fn census(
    interior: &Interior,
    mut provides: impl FnMut(BlockPos) -> Option<(Capability, u64)>,
) -> Points {
    let mut points = Points::default();
    let mut shell = BTreeSet::new();
    const SIDES: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];
    for run in interior.runs() {
        for y in run.lo..=run.hi {
            let here = BlockPos::new(run.x, y, run.z);
            if let Some((capability, amount)) = provides(here) {
                points.add(capability, amount);
            }
            for step in SIDES {
                let next = here.offset(step);
                if !interior.contains(next) {
                    shell.insert(next);
                }
            }
        }
        shell.insert(BlockPos::new(run.x, run.lo - 1, run.z));
        shell.insert(BlockPos::new(run.x, run.hi + 1, run.z));
    }
    for (capability, amount) in shell.into_iter().filter_map(provides) {
        points.add(capability, amount);
    }
    points
}
