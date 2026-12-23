//! 区域建造器后期规则：一至三型的区域上限与速率、升级件、五种操作的结算、卷尺与测绘桩选区。
//!
//! 全部为整数运算，只依赖游戏时间（毫秒）；同样输入得到同样结果。数值取自登记册说明列，
//! 升级件的叠放细则为提议值，见分片 README“待设计”。撤销在 [`undo`]，移动、铺线、机器配置在 [`modes`]。

use mw_coord::Coord;

pub mod modes;
pub mod undo;

/// 方块格坐标。
pub type Cell = [Coord; 3];

/// 每放置或清除一块的基础耗能。
pub const ENERGY_PER_BLOCK: u64 = 10;
/// 每台最多装的速率或节能升级件数。
pub const UPGRADE_SLOTS: usize = 2;

/// 区域建造器型号，与产线级别脱钩。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// 一型：16 立方、每秒 20 块，三级产线解锁。
    L1,
    /// 二型：32 立方、每秒 80 块，四级产线。
    L2,
    /// 三型：64 立方、每秒 320 块，五级产线。
    L3,
}

impl Tier {
    /// 全部型号。
    pub const ALL: [Tier; 3] = [Tier::L1, Tier::L2, Tier::L3];

    /// 登记标识。
    pub fn id(self) -> &'static str {
        match self {
            Tier::L1 => "base:area_builder_l1",
            Tier::L2 => "base:area_builder_l2",
            Tier::L3 => "base:area_builder_l3",
        }
    }

    /// 区域每条边的上限（块）。
    pub fn edge_limit(self) -> u32 {
        match self {
            Tier::L1 => 16,
            Tier::L2 => 32,
            Tier::L3 => 64,
        }
    }

    /// 基础每秒块数。
    pub fn base_rate(self) -> u64 {
        match self {
            Tier::L1 => 20,
            Tier::L2 => 80,
            Tier::L3 => 320,
        }
    }

    /// 解锁所需的产线级别（提议值）。
    pub fn unlock_line_tier(self) -> u8 {
        match self {
            Tier::L1 => 3,
            Tier::L2 => 4,
            Tier::L3 => 5,
        }
    }
}

/// 区域建造器的五种操作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// 填充：每块放置，耗料。
    Fill,
    /// 清除：每块挖回，占存放空间。
    Clear,
    /// 替换：每块先挖回旧块再放新块，既耗料又占空间。
    Replace,
    /// 复制：只记录，不放不挖，不耗能（提议）。
    Copy,
    /// 粘贴：按记录放置，耗料。
    Paste,
}

/// 升级件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upgrade {
    /// 增速升级件：每秒速率翻倍，单块耗能不变。
    Rate,
    /// 节能升级件：每块耗能减半。
    Saving,
}

/// 装升级件的错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeError {
    /// 已装满 [`UPGRADE_SLOTS`] 件。
    SlotsFull,
    /// 同种升级件不叠加。
    Duplicate,
}

/// 一台建造器的型号与已装升级件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Builder {
    /// 型号。
    pub tier: Tier,
    /// 已装的速率与节能升级件。
    pub upgrades: Vec<Upgrade>,
    /// 是否装了取料接口件。
    pub link: bool,
}

impl Builder {
    /// 新建一台无升级件的建造器。
    pub fn new(tier: Tier) -> Self {
        Builder {
            tier,
            upgrades: Vec::new(),
            link: false,
        }
    }

    /// 装一件升级件；满 2 件或同种重复都拒绝，原状不变。
    pub fn install(&mut self, up: Upgrade) -> Result<(), UpgradeError> {
        if self.upgrades.contains(&up) {
            return Err(UpgradeError::Duplicate);
        }
        if self.upgrades.len() >= UPGRADE_SLOTS {
            return Err(UpgradeError::SlotsFull);
        }
        self.upgrades.push(up);
        Ok(())
    }

    /// 每秒放置或清除的块数。
    pub fn rate(&self) -> u64 {
        let k = if self.upgrades.contains(&Upgrade::Rate) {
            2
        } else {
            1
        };
        self.tier.base_rate() * k
    }

    /// 单块耗能。
    pub fn energy_per_block(&self) -> u64 {
        if self.upgrades.contains(&Upgrade::Saving) {
            ENERGY_PER_BLOCK / 2
        } else {
            ENERGY_PER_BLOCK
        }
    }

    /// 满速每秒耗能。
    pub fn power_per_s(&self) -> u64 {
        self.rate() * self.energy_per_block()
    }

    /// 可用库存或空间：背包加上（装了取料接口件时的）联网存储，没装则只算背包。
    pub fn usable(&self, backpack: u64, network: u64) -> u64 {
        backpack + if self.link { network } else { 0 }
    }
}

/// 长方体选区，两角含在内。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    /// 各轴最小角。
    pub min: Cell,
    /// 各轴最大角。
    pub max: Cell,
}

impl Region {
    /// 由任意两个对角格得到选区。
    pub fn from_corners(a: Cell, b: Cell) -> Region {
        Region {
            min: [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
            max: [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])],
        }
    }

    /// 三轴边长（块数）。
    pub fn dims(&self) -> [u32; 3] {
        [0, 1, 2].map(|i| (self.max[i] - self.min[i]) as u32 + 1)
    }

    /// 体积（块数）。
    pub fn volume(&self) -> u64 {
        self.dims().iter().map(|&d| d as u64).product()
    }

    /// 每条边都不超过该型号的上限。
    pub fn fits(&self, tier: Tier) -> bool {
        self.dims().iter().all(|&d| d <= tier.edge_limit())
    }
}

/// 一次操作的资源限制。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// 可取的材料块数（背包与可用存储之和）。
    pub stock: u64,
    /// 可退回的空位块数。
    pub space: u64,
    /// 可用能量。
    pub energy: u64,
}

/// 停下的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// 缺料，`missing` 为整个区域还差的块数。
    Stock {
        /// 缺口块数。
        missing: u64,
    },
    /// 退料空间不足，剩余方块不动。
    Space {
        /// 未处理块数。
        remaining: u64,
    },
    /// 能量不足。
    Energy,
}

/// 一次推进的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// 已处理块数。
    pub done: u64,
    /// 已耗能量。
    pub energy_used: u64,
    /// 完成这些块用的毫秒数（向上取整）。
    pub elapsed_ms: u64,
    /// 因资源停下的原因；因时间用尽而没做完时为 `None`。
    pub stop: Option<Stop>,
}

/// 推进 `budget_ms` 毫秒（游戏时间）：按速率逐块执行，资源先用尽就停在当前位置。
pub fn advance(b: &Builder, op: Op, region: &Region, lim: Limits, budget_ms: u64) -> Outcome {
    let total = region.volume();
    let (per_block, need_stock, need_space) = match op {
        Op::Fill | Op::Paste => (b.energy_per_block(), true, false),
        Op::Clear => (b.energy_per_block(), false, true),
        Op::Replace => (b.energy_per_block(), true, true),
        Op::Copy => (0, false, false),
    };
    let timed = if op == Op::Copy {
        total
    } else {
        (b.rate() * budget_ms / 1000).min(total)
    };
    let by_stock = if need_stock { lim.stock } else { u64::MAX };
    let by_space = if need_space { lim.space } else { u64::MAX };
    let by_energy = lim.energy.checked_div(per_block).unwrap_or(u64::MAX);
    let cap = by_stock.min(by_space).min(by_energy);
    let done = timed.min(cap);
    let stop = if cap >= timed {
        None
    } else if by_stock == cap {
        Some(Stop::Stock {
            missing: total - done,
        })
    } else if by_space == cap {
        Some(Stop::Space {
            remaining: total - done,
        })
    } else {
        Some(Stop::Energy)
    };
    let elapsed_ms = if op == Op::Copy {
        0
    } else {
        (done * 1000).div_ceil(b.rate())
    };
    Outcome {
        done,
        energy_used: done * per_block,
        elapsed_ms,
        stop,
    }
}
