//! 野生植物规则：野生浆果丛与野生纤维草的采集与再生、移栽成种子袋，以及纤维编绳、树脂熬胶。
//!
//! 再生只依赖游戏时间（毫秒），采摘时记下时刻，到期即恢复，离线或卸载照常结算。
//! 全部为整数运算，同样输入得到同样结果。

use crate::{Traits, WildDef, WILD_TRAITS};
use mw_genome::Window;

/// 野生浆果丛每次采摘得到的浆果数。
pub const BERRY_PER_PICK: u32 = 3;
/// 野生浆果丛采后重新结果的等待时间，10 分钟。
pub const BERRY_REGEN_MS: u64 = 600_000;
/// 野生纤维草每次割得的纤维数。
pub const FIBER_PER_CUT: u32 = 2;
/// 野生纤维草割后长回的等待时间，15 分钟。
pub const FIBER_REGEN_MS: u64 = 900_000;
/// 纤维草作物的气候窗口：温度 温±2，湿度 常±1。
pub const FIBER_CROP_WINDOW: Window = Window {
    temp: 2,
    temp_tol: 2,
    humid: 1,
    humid_tol: 1,
};
/// 编成 1 份绳所需的纤维数（设计文档提案值）。
pub const FIBER_PER_ROPE: u32 = 3;
/// 熬成 1 份胶所需的树脂数（设计文档提案值）。
pub const RESIN_PER_GLUE: u32 = 1;

/// 可用移栽铲挖回的野生植物种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WildKind {
    /// 野生浆果丛。
    BerryBush,
    /// 野生纤维草。
    FiberGrass,
}

impl WildKind {
    /// 野外方块的登记标识。
    pub fn block_id(self) -> &'static str {
        match self {
            Self::BerryBush => "base:wild_berry_bush",
            Self::FiberGrass => "base:wild_fiber_grass",
        }
    }
    /// 采摘产物的物品标识：浆果丛得浆果，纤维草得纤维。
    pub fn yield_item(self) -> &'static str {
        match self {
            Self::BerryBush => "base:produce_berry",
            Self::FiberGrass => "base:fiber",
        }
    }
    /// 移栽后得到的种子袋物品标识。
    pub fn seed_item(self) -> &'static str {
        match self {
            Self::BerryBush => "base:seed_berry",
            Self::FiberGrass => "base:seed_fiber",
        }
    }
    /// 移栽后作物的登记标识。
    pub fn crop_id(self) -> &'static str {
        match self {
            Self::BerryBush => "base:crop_berry",
            Self::FiberGrass => "base:crop_fiber",
        }
    }
    /// 每次采摘的产量。
    pub fn amount(self) -> u32 {
        match self {
            Self::BerryBush => BERRY_PER_PICK,
            Self::FiberGrass => FIBER_PER_CUT,
        }
    }
    /// 再生等待时间，单位毫秒。
    pub fn regen_ms(self) -> u64 {
        match self {
            Self::BerryBush => BERRY_REGEN_MS,
            Self::FiberGrass => FIBER_REGEN_MS,
        }
    }
}

/// 生成该种类的野生植物定义；出现区域的气候窗口由区域表提供。
pub fn wild_def(kind: WildKind, window: Window) -> WildDef {
    WildDef {
        id: kind.block_id().to_owned(),
        window,
        regen_ms: kind.regen_ms(),
        amount: kind.amount(),
    }
}

/// 移栽铲挖出的种子袋。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeedBag {
    /// 种子袋物品标识。
    pub item: &'static str,
    /// 种子袋对应的作物标识。
    pub crop: &'static str,
    /// 种子袋携带的性状，野生品系固定为长势 2、结实 2、抗性 2。
    pub traits: Traits,
}

/// 用移栽铲把野生植物挖成种子袋，性状为野生品系。
pub fn transplant(kind: WildKind) -> SeedBag {
    SeedBag {
        item: kind.seed_item(),
        crop: kind.crop_id(),
        traits: WILD_TRAITS,
    }
}

/// 把纤维编成绳，返回（绳的份数，剩余纤维）。
pub fn braid_rope(fiber: u32) -> (u32, u32) {
    (fiber / FIBER_PER_ROPE, fiber % FIBER_PER_ROPE)
}

/// 把树脂熬成胶，返回胶的份数（一比一，不剩余）。
pub fn boil_glue(resin: u32) -> u32 {
    resin / RESIN_PER_GLUE
}
