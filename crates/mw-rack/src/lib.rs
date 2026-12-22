//! 通用机柜：把插在机柜里的设备换算成一组汇总数字。
//!
//! 机柜方块只有一种，每格 2 个插槽；上下叠放的 1 至 3 格合成一个机柜。插进去的是定制机（成品，只干一件事），或服务器（自己配处理器、
//! 内存和软件）。软件是一张数据表：看哪个配件、给哪个数字、各档多少。本包不认识世界、物品、
//! 电网和排队；谁读这些数字、机柜是否贴着供能柱、缺电停不停机，都由调用方决定。
//! 设计见 `docs/design/foundation/rack.md`。
//!
//! 汇总只在摆放或插拔变化时需要重算，调用方应缓存 [`Totals`]，不必每刻调用。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod builtin;
mod catalog;
mod stack;
mod totals;

pub use catalog::{Appliance, Catalog, CatalogError, Row, Software, Source};
pub use stack::{stack_of, Stack};
pub use totals::{Cabinet, Totals};

/// 一格机柜方块的插槽数。
pub const SLOTS_PER_BLOCK: usize = 2;
/// 一个机柜最多叠几格。
pub const MAX_HEIGHT: usize = 3;
/// 所有机柜合计最多给出的索引点。
pub const MAX_INDEX_POINTS: u32 = 12;
/// 所有机柜合计最多记住的缓存品种。
pub const MAX_CACHE_KINDS: u32 = 24;
/// 服务器机箱自身耗电。
pub const CHASSIS_POWER: u32 = 6;
/// 三档处理器的耗电。
pub const CPU_POWER: [u32; 3] = [8, 20, 48];
/// 三档内存的耗电。
pub const MEMORY_POWER: [u32; 3] = [2, 5, 12];

/// 处理器和内存的档位。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// 一档。
    #[default]
    One,
    /// 二档。
    Two,
    /// 三档。
    Three,
}

impl Tier {
    /// 从 0 起的下标，用于查三档数值表。
    pub fn index(self) -> usize {
        self as usize
    }
}

/// 软件或定制机能给出的数字。集合是封闭的：模组软件只能从这里面选。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// 每刻算力份数。相加。
    Units,
    /// 合成订单调度位。相加。
    Slots,
    /// 索引点。相加，上限 [`MAX_INDEX_POINTS`]。
    IndexPoints,
    /// 缓存品种数。相加，上限 [`MAX_CACHE_KINDS`]。
    CacheKinds,
    /// 负荷调度规则条数。只取最多的一台。
    GridRules,
    /// 负荷调度的反应间隔（刻）。随 [`Effect::GridRules`] 取同一台。
    GridReactTicks,
    /// 用电预测能提前的游戏分钟数。只取最长的一台。
    ForecastMinutes,
    /// 用电预测的重算间隔（刻）。随 [`Effect::ForecastMinutes`] 取同一台。
    ForecastEveryTicks,
    /// 监控画面路数。只取最多的一台。
    CameraFeeds,
    /// 监控每秒帧数。随 [`Effect::CameraFeeds`] 取同一台。
    CameraFps,
}

/// 一个插槽里装的东西。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Slot {
    /// 空。
    #[default]
    Empty,
    /// 定制机，按标识从 [`Catalog`] 里查。
    Appliance(String),
    /// 服务器。
    Server {
        /// 处理器档位；没装处理器时整台不给数字。
        cpu: Option<Tier>,
        /// 内存档位；没装内存时整台不给数字。
        memory: Option<Tier>,
        /// 装的软件标识；没装软件时只耗电。
        software: Option<String>,
    },
}
