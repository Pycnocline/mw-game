//! 随身与场地小物件：靶块、计步器、掉落收集器、砍刀。

use super::{Axis, Pos};
use crate::inventory::Inventory;
use crate::item::{ItemRegistry, ItemStack};
use mw_coord::coord;

/// 靶块：被击中输出信号并显示命中次数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TargetBlock {
    hits: u32,
    signal: bool,
}

impl TargetBlock {
    /// 被击中一次：命中次数加一、输出信号，返回新的次数。
    pub fn hit(&mut self) -> u32 {
        self.hits = self.hits.saturating_add(1);
        self.signal = true;
        self.hits
    }

    /// 信号收回（由接线层在脉冲结束时调用）。
    pub fn release_signal(&mut self) {
        self.signal = false;
    }

    /// 当前是否输出信号。
    pub fn signal(&self) -> bool {
        self.signal
    }

    /// 命中次数。
    pub fn hits(&self) -> u32 {
        self.hits
    }
}

/// 个人统计中与计步器相关的部分。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PersonalStats {
    /// 累计步数。
    pub steps: u64,
}

/// 计步器的显示内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PedometerReadout {
    /// 累计步数。
    pub steps: u64,
    /// 当前速度，毫米每秒。
    pub speed_mm_per_s: u64,
}

/// 记录走过的步数，直接写入个人统计（不要求手持）。
pub fn record_steps(stats: &mut PersonalStats, n: u64) {
    stats.steps = stats.steps.saturating_add(n);
}

/// 手持计步器的显示：未手持返回 `None`；速度 = 距离（毫米）× 1000 ÷ 用时（毫秒），向下取整，用时为 0 记 0。
pub fn pedometer_readout(
    held: bool,
    stats: &PersonalStats,
    distance_mm: u64,
    dt_ms: u64,
) -> Option<PedometerReadout> {
    held.then(|| PedometerReadout {
        steps: stats.steps,
        speed_mm_per_s: (distance_mm * 1000).checked_div(dt_ms).unwrap_or(0),
    })
}

/// 掉落收集器内置仓库的格数。
pub const COLLECTOR_SLOTS: usize = 9;
/// 收集范围的尺寸（东西 5、竖直 3、南北 5），以收集器为中心。
pub const COLLECTOR_SIZE: (i32, i32, i32) = (5, 3, 5);

/// 掉落收集器：把范围内的掉落物吸入内置 9 格仓库，可被物流抽取，不耗电。
#[derive(Clone, Debug)]
pub struct DropCollector {
    pos: Pos,
    store: Inventory,
}

impl DropCollector {
    /// 在 `pos` 放置一个空的收集器。
    pub fn new(pos: Pos) -> Self {
        Self {
            pos,
            store: Inventory::new(COLLECTOR_SLOTS),
        }
    }

    /// 位置 `p` 是否在收集范围内。
    pub fn in_range(&self, p: Pos) -> bool {
        let (sx, sy, sz) = COLLECTOR_SIZE;
        (p.0 - self.pos.0).abs() <= coord(sx / 2)
            && (p.1 - self.pos.1).abs() <= coord(sy / 2)
            && (p.2 - self.pos.2).abs() <= coord(sz / 2)
    }

    /// 吸入位于 `at` 的掉落物；范围外原样返回，仓库放不下的部分也作为余量返回。
    pub fn absorb(&mut self, reg: &ItemRegistry, at: Pos, drop: ItemStack) -> Option<ItemStack> {
        if !self.in_range(at) {
            return Some(drop);
        }
        self.store.insert(reg, drop)
    }

    /// 物流抽取：从第 `slot` 格取出最多 `n` 件。
    pub fn extract(&mut self, slot: usize, n: u32) -> Option<ItemStack> {
        (slot < self.store.len())
            .then(|| self.store.take_from(slot, n))
            .flatten()
    }

    /// 内置仓库（只读）。
    pub fn store(&self) -> &Inventory {
        &self.store
    }

    /// 耗电：恒为 0。
    pub fn power_cost(&self) -> u32 {
        0
    }
}

/// 砍刀能清除的植被。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Growth {
    /// 草。
    Grass,
    /// 叶。
    Leaf,
    /// 藤。
    Vine,
}

/// 一击的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sweep {
    /// 被清除的位置与植被；掉落只取这些植被的普通掉落，其他方块不受影响、不产生掉落。
    pub cleared: Vec<(Pos, Growth)>,
    /// 耐久损耗次数：一击算一次，与清除块数无关（点数未给，见分片说明）。
    pub wear_events: u32,
}

/// 砍刀一击：清除以 `target` 为中心、垂直于 `facing` 轴的 3×3 范围内的草、叶、藤。
/// `world` 给出各位置的植被（非植被为 `None`）。结果按位置排序。
pub fn machete_sweep(target: Pos, facing: Axis, world: &dyn Fn(Pos) -> Option<Growth>) -> Sweep {
    let mut cleared = Vec::new();
    for a in -1..=1 {
        for b in -1..=1 {
            let p = match facing {
                Axis::X => (target.0, target.1 + a, target.2 + b),
                Axis::Y => (target.0 + a, target.1, target.2 + b),
                Axis::Z => (target.0 + a, target.1 + b, target.2),
            };
            if let Some(g) = world(p) {
                cleared.push((p, g));
            }
        }
    }
    cleared.sort_by_key(|(p, _)| *p);
    Sweep {
        cleared,
        wear_events: 1,
    }
}
