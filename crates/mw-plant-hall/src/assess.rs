//! 按厂房类型的条件表定级并列出缺项。

use mw_enclosure::Interior;

use crate::air::Supply;
use crate::census::{Capability, Points, FILTER_GRADES};
use crate::nest::MAX_DEPTH;

/// 需求量随什么增长。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Per {
    /// 固定数量。
    Hall,
    /// 每这么多内部格需要一份（向上取整）。
    Cells(u64),
    /// 每这么多占地列需要一份（向上取整）。
    Columns(u64),
}

/// 一条条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Need {
    /// 需要的能力。
    pub capability: Capability,
    /// 每份点数。
    pub amount: u64,
    /// 份数依据。
    pub per: Per,
}

impl Need {
    /// 在给定内部上需要的点数。
    pub fn required(&self, interior: &Interior) -> u64 {
        let shares = match self.per {
            Per::Hall => 1,
            Per::Cells(n) => interior.cells().div_ceil(n.max(1)),
            Per::Columns(n) => (interior.columns() as u64).div_ceil(n.max(1)),
        };
        self.amount.saturating_mul(shares)
    }
}

/// 厂房类型：条件表由内容层声明。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HallType {
    /// 类型名。
    pub name: String,
    /// 开工最低洁净度；0 表示不要求洁净。
    pub min_cleanliness: u8,
    /// 除过滤器外的能力条件。过滤风量由体积决定，不在此声明。
    pub needs: Vec<Need>,
    /// 厂内有没有自己的生产线。没有的（反应堆大楼）只给里面的大型设备提供条件，
    /// 不碰厂内任何出入口：那些口是设备自己的。
    pub produces: bool,
}

/// 一项缺失。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// 能力点不足。
    Points {
        /// 能力。
        capability: Capability,
        /// 现有。
        have: u64,
        /// 需要。
        need: u64,
    },
    /// 过滤器等级达不到类型要求的洁净度。
    Grade {
        /// 当前上限。
        ceiling: u8,
        /// 需要。
        need: u8,
    },
    /// 嵌套超过上限。
    TooDeep(usize),
}

/// 按占地分的规模档。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    /// 占地不足 1,000 列。
    Small,
    /// 占地 1,000 至 9,999 列。
    Medium,
    /// 占地 10,000 列及以上。
    Large,
}

/// 定级结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    /// 规模档。
    pub size: Size,
    /// 过滤决定的洁净度上限，没有过滤器时为 0。
    pub ceiling: u8,
    /// 过滤总风量。
    pub airflow: u64,
    /// 缺项；为空表示条件满足。
    pub missing: Vec<Missing>,
}

impl Assessment {
    /// 交给 [`crate::Air::advance`] 的供给状态。
    pub fn supply(&self, interior: &Interior, sealed: bool, powered: bool) -> Supply {
        Supply {
            sealed,
            powered,
            airflow: self.airflow,
            volume: interior.cells(),
            ceiling: self.ceiling,
        }
    }
}

/// 上限取风量足以覆盖体积的最高等级；都覆盖不了时取最低的已装等级。
fn ceiling(points: &Points, volume: u64) -> u8 {
    let covering = (1..=3).rev().find(|&g| points.airflow(g) >= volume);
    let lowest = || (1..=3).find(|&g| points.get(Capability::Filter(g)) > 0);
    covering
        .or_else(lowest)
        .map_or(0, |g| FILTER_GRADES[usize::from(g) - 1])
}

/// 按条件表评定一间厂房。`depth` 来自 [`crate::depths`]。
pub fn evaluate(hall: &HallType, interior: &Interior, points: &Points, depth: usize) -> Assessment {
    let size = match interior.columns() {
        0..=999 => Size::Small,
        1000..=9999 => Size::Medium,
        _ => Size::Large,
    };
    let ceiling = ceiling(points, interior.cells());
    let mut missing = Vec::new();
    if depth > MAX_DEPTH {
        missing.push(Missing::TooDeep(depth));
    }
    if ceiling < hall.min_cleanliness {
        missing.push(Missing::Grade {
            ceiling,
            need: hall.min_cleanliness,
        });
    }
    for need in &hall.needs {
        let (have, want) = (points.get(need.capability), need.required(interior));
        if have < want {
            missing.push(Missing::Points {
                capability: need.capability,
                have,
                need: want,
            });
        }
    }
    Assessment {
        size,
        ceiling,
        airflow: points.airflow(1),
        missing,
    }
}
