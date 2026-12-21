//! 冶炼控制器成形后的暂定炉参数。

/// 一档加热功率，单位每秒；每升一档乘 3，与能量口额定功率的档位倍率一致（待平衡）。
pub const HEAT_POWER_T1: u64 = 20;
/// 一档每个工位运行时的功率，单位每秒；每升一档乘 3（待平衡）。
pub const RUN_POWER_T1: u64 = 6;
/// 配方最低炉温，度（待平衡）。
pub const RECIPE_DEG: u32 = 1000;
/// 一批的基础工时，毫秒（待平衡）。
pub const BATCH_MS: u64 = 4000;
/// 每块耐火砖支撑的批数，取自分片 `industry-structures-2`。
pub const BATCHES_PER_BRICK: u64 = 20;
/// 控制器最高档位，取自蓝图表。
pub const MAX_TIER: u8 = 4;
/// 一批消耗的矿石件数（待平衡）。与暂定冶炼配方 `shardm_ore_smelt_*` 的输入比例一致，
/// 不独立发明比例。
pub const ORE_PER_BATCH: u32 = 3;
/// 一批产出的热锭件数（待平衡）。与暂定冶炼配方的主产出一致。
pub const HOT_PER_BATCH: u32 = 2;
/// 一批副产的炉渣件数（待平衡）。与暂定冶炼配方的第二产出一致，使每批 3 矿 = 2 热锭 + 1 炉渣，
/// 物品守恒；批完成时与热锭一同放进出料口。
pub const SLAG_PER_BATCH: u32 = 1;
/// 一批消耗的冷却液，毫升（待平衡）。炉衬冷却与排气用的最简版：放行一批时从流体入口口的罐里扣。
/// 蓝图没有流体口的炉子不要求冷却液。
pub const COOLANT_ML_PER_BATCH: u32 = 10;
/// 流体入口口的罐容，毫升（待平衡），与 `shell_machines.json` 的 `port_fluid_in_t1` 一致。
pub const FLUID_PORT_ML: u32 = 2000;
/// 一批副产的烟尘件数（待平衡）：批完成时放进排放口；排放口放不下本批就不放行新批。
/// 没有排放口的炉子不产烟尘（不凭空造物），烟尘物品是分片 `industry-structures-2` 已声明的 `soot`。
pub const SOOT_PER_BATCH: u32 = 1;
/// 耗材口与排放口的单种物品容量（待平衡），与 `shell_machines.json` 的 `port_supply`、`port_exhaust` 一致。
pub const SUPPLY_CAP: u32 = 64;
/// 炉衬格每种炉衬最多装的件数：装一块就生效，不消耗。
pub const LINER_SLOT_CAP: u32 = 1;
/// 炉里一次最多备的耐火砖块数：耗材口里的砖在炉子缺砖前补进炉里，补到这个数为止。
pub const BRICK_BUFFER: u32 = 1;
/// 物料入口、出料口的单种物品容量（待平衡），与 `shell_machines.json` 的 `port_item_*` 一致。
pub const PORT_CAP: u32 = 64;

/// 第 `tier` 档（1 至 4）的加热功率。
pub const fn heat_power(tier: u8) -> u64 {
    HEAT_POWER_T1 * 3u64.pow(tier as u32 - 1)
}

/// 第 `tier` 档（1 至 4）每个工位的运行功率。
pub const fn run_power(tier: u8) -> u64 {
    RUN_POWER_T1 * 3u64.pow(tier as u32 - 1)
}
