//! 库网算力：控制核和处理核换算成分区的排队容量，以及各类请求花多少。排队本身在 `mw-zone`。

use mw_zone::Capacity;

/// 一个隔离口每刻最多借过去的份数。
pub const GATE_UNITS: u32 = 6;
/// 没有控制核的分区也有的保底算力，每刻份数。
pub const BASE_UNITS: u32 = 4;
/// 每块控制核每刻多给的份数。
pub const CORE_UNITS: u32 = 8;
/// 单个请求每刻最多推进的份数。
pub const PER_REQUEST: u32 = 4;
/// 没有处理核时能同时做的订单数。
pub const BASE_SLOTS: u32 = 2;
/// 一张合成订单开工前要花的份数。
pub const CRAFT_COST: u32 = 12;

/// 算力来源给分区添的东西。控制核、处理核以及以后的机房设备都只经过这个类型，
/// 排队代码不认识具体方块。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Supply {
    /// 每刻算力份数。
    pub units: u32,
    /// 能同时做的订单数。
    pub slots: u32,
}

impl Supply {
    /// 一块控制核。
    pub const CORE: Supply = Supply {
        units: CORE_UNITS,
        slots: 0,
    };

    /// `lanes` 路的处理设备。
    pub fn lanes(lanes: u32) -> Supply {
        Supply {
            units: 0,
            slots: lanes,
        }
    }

    /// 两份来源合在一起。
    pub fn plus(self, other: Supply) -> Supply {
        Supply {
            units: self.units.saturating_add(other.units),
            slots: self.slots.saturating_add(other.slots),
        }
    }
}

/// 一个分区的容量：保底值加上全部来源。
pub fn capacity(supply: Supply) -> Capacity {
    Capacity {
        units: BASE_UNITS.saturating_add(supply.units),
        per_request: PER_REQUEST,
        slots: BASE_SLOTS.saturating_add(supply.slots),
    }
}
