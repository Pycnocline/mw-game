//! 蚀钢工具（四、五级）的连锁采掘、蚀钢锭与游离谐副产。
//!
//! 数值只取登记册说明列：连锁采掘最多 9 格，每格多耗 1 点耐久；蚀钢锭稳定度 80，
//! 每个副产游离谐 2。游离谐不作用于玩家。全部整数，无随机。

use crate::tool::ToolState;

/// 连锁采掘一次最多采的格数。
pub const CHAIN_LIMIT: u32 = 9;
/// 连锁采掘每格额外耗的耐久。
pub const CHAIN_EXTRA_WEAR: u32 = 1;
/// 蚀钢锭要求的注谐稳定度。
pub const INGOT_STABILITY: i32 = 80;
/// 每个蚀钢锭副产的游离谐。
pub const INGOT_FREE_ESSENCE: u32 = 2;
/// 游离谐是否作用于玩家：不作用。
pub const FREE_ESSENCE_AFFECTS_PLAYER: bool = false;

/// 蚀钢工具类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecayKind {
    /// 镐。
    Pickaxe,
    /// 斧。
    Axe,
    /// 铲。
    Shovel,
}

/// 登记册里的六件蚀钢工具：`(id, 类别, 档位)`。
pub const DECAY_TOOLS: [(&str, DecayKind, u8); 6] = [
    ("base:decay_steel_pickaxe_t4", DecayKind::Pickaxe, 4),
    ("base:decay_steel_axe_t4", DecayKind::Axe, 4),
    ("base:decay_steel_shovel_t4", DecayKind::Shovel, 4),
    ("base:decay_steel_pickaxe_t5", DecayKind::Pickaxe, 5),
    ("base:decay_steel_axe_t5", DecayKind::Axe, 5),
    ("base:decay_steel_shovel_t5", DecayKind::Shovel, 5),
];

/// 该 id 是否是会连锁采掘的蚀钢工具。
pub fn is_chain_tool(id: &str) -> bool {
    DECAY_TOOLS.iter().any(|(i, _, _)| *i == id)
}

/// 一次连锁采掘的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainResult {
    /// 实际采下的格数。
    pub mined: u32,
    /// 这次耗掉的总耐久。
    pub wear: u32,
    /// 采完后工具是否损坏。
    pub broken: bool,
}

/// 连锁采掘：`adjacent` 是含起点在内、相邻同类方块的总数，`max` 是工具耐久上限，
/// `base_wear` 是每格普通采掘耗的耐久。每格耗 `base_wear + 1`；工具中途损坏就停在那一格。
pub fn chain_mine(tool: &mut ToolState, max: u32, adjacent: u32, base_wear: u32) -> ChainResult {
    let before = tool.wear;
    let mut mined = 0;
    while mined < adjacent.min(CHAIN_LIMIT) && !tool.is_broken(max) {
        tool.use_once(max, base_wear + CHAIN_EXTRA_WEAR);
        mined += 1;
    }
    ChainResult {
        mined,
        wear: tool.wear - before,
        broken: tool.is_broken(max),
    }
}

/// 注谐蚀钢锭能否开工：稳定度达到 80。
pub fn can_infuse_ingot(stability: i32) -> bool {
    stability >= INGOT_STABILITY
}

/// 产出 `ingots` 个蚀钢锭时副产的游离谐总量。
pub fn free_essence_for(ingots: u32) -> u32 {
    ingots * INGOT_FREE_ESSENCE
}
