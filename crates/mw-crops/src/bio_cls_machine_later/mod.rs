//! 农业与生物 · 机器与方块（later）规则：定时机器的周期与耗电、液化、批量注入、取种、杂交、鱼池、
//! 汁嘴、集雨桶、肥沃农田、遮光罩与补光灯、宴席桌、农区接口。
//!
//! 全部整数运算，只依赖游戏时间与传入的存货；同样输入得到同样结果。
//! 带“提议”的数值在分片里标 `provisional: true`，这里照说明列取值，不自行调整。
//! 份量单位：流体与肥料以 1/4 份计，载体液以 1/8 份计。

mod breed;
mod farm;
pub use breed::*;
pub use farm::*;

/// 定时机器的周期与功率。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    /// 登记标识。
    pub id: &'static str,
    /// 一个周期的游戏毫秒数；不按周期运转的为 0。
    pub period_ms: u64,
    /// 功率，点每秒。
    pub power_per_s: u64,
}

impl Spec {
    /// 经过 `elapsed_ms` 毫秒完成的整周期数；无周期的机器返回 0。
    pub fn cycles(self, elapsed_ms: u64) -> u64 {
        elapsed_ms.checked_div(self.period_ms).unwrap_or(0)
    }
    /// 运转 `ms` 毫秒的耗电，单位为千分点（每秒 1 点即每毫秒 1 千分点）。
    pub fn energy_milli(self, ms: u64) -> u64 {
        ms.saturating_mul(self.power_per_s)
    }
}

const fn spec(id: &'static str, period_ms: u64, power_per_s: u64) -> Spec {
    Spec {
        id,
        period_ms,
        power_per_s,
    }
}

/// 诱变剂合成机：40 秒，每秒 32。
pub const MUTAGEN_MAKER: Spec = spec("base:mutagen_maker_t3", 40_000, 32);
/// 蛋白液化机：20 秒，每秒 16。
pub const LIQUEFIER: Spec = spec("base:liquefier_t2", 20_000, 16);
/// 批量注入台：150 秒，每秒 48。
pub const INJECTOR_ARRAY: Spec = spec("base:injector_array_t3", 150_000, 48);
/// 锯木台：12 秒，每秒 4。
pub const SAWMILL: Spec = spec("base:sawmill_t1", 12_000, 4);
/// 苗圃：3 分钟，每秒 8。
pub const NURSERY: Spec = spec("base:nursery_t2", 180_000, 8);
/// 取种机：10 秒，每秒 2。
pub const SEED_EXTRACTOR: Spec = spec("base:seed_extractor_t1", 10_000, 2);
/// 作物杂交机：90 秒，每秒 16。
pub const CROP_BREEDER: Spec = spec("base:crop_breeder_t3", 90_000, 16);
/// 定向杂交台：300 秒，每秒 32。
pub const CROP_SYNTH: Spec = spec("base:crop_synth_t4", 300_000, 32);
/// 大型养鱼塘：2 分钟，每秒 16。
pub const FISH_POND_T3: Spec = spec("base:fish_pond_t3", 120_000, 16);
/// 养鱼塘：6 分钟，不耗能。
pub const FISH_POND_T1: Spec = spec("base:fish_pond_t1", 360_000, 0);
/// 鱼篓：10 分钟，不耗能。
pub const FISH_TRAP: Spec = spec("base:fish_trap", 600_000, 0);
/// 汁嘴：10 分钟，不耗能。
pub const SAP_TAP: Spec = spec("base:sap_tap", 600_000, 0);
/// 冷柜：常开，每秒 4。
pub const COLD_CABINET: Spec = spec("base:cold_cabinet_t1", 0, 4);
/// 补光灯：常开，每秒 2。
pub const GROW_LAMP: Spec = spec("base:grow_lamp_t1", 0, 2);

/// 冷柜储物格数。
pub const COLD_CABINET_SLOTS: usize = 18;
/// 厨房方块上限（地砖与台面都计入）。
pub const KITCHEN_BLOCK_CAP: usize = 32;
/// 厨房地砖连接的最大间隔格数。
pub const KITCHEN_FLOOR_GAP: u32 = 4;
/// 染料色数（釉陶砖、彩绘玻璃、厨房地砖、蜡烛）。
pub const DYE_COLORS: u8 = 12;
/// 蜡烛亮度。
pub const CANDLE_LIGHT: u8 = 8;
/// 宴席桌最多放入的份数。
pub const FEAST_MAX_PORTIONS: u32 = 4;

/// 厨房地砖是否把相隔 `gap` 格的两个厨房方块视为相连。
pub fn floor_links(gap: u32) -> bool {
    gap <= KITCHEN_FLOOR_GAP
}

/// 宴席桌分餐：邻近 `diners` 位玩家各取一份，返回（取走份数，桌上剩余份数）。
/// 放入份数超过 4 的按 4 份算；每位取走者各自计入饮食多样。
pub fn feast_share(portions: u32, diners: u32) -> (u32, u32) {
    let on_table = portions.min(FEAST_MAX_PORTIONS);
    let taken = on_table.min(diners);
    (taken, on_table - taken)
}

/// 诱变剂合成：1 份提取液加 1 份痕量碎粉得 1 份诱变剂。
/// 返回（得诱变剂份数，剩余提取液，剩余痕量碎粉）。
pub fn mutagen_batch(extract: u32, fines: u32, elapsed_ms: u64) -> (u32, u32, u32) {
    let by_time = MUTAGEN_MAKER.cycles(elapsed_ms).min(u64::from(u32::MAX)) as u32;
    let n = by_time.min(extract).min(fines);
    (n, extract - n, fines - n)
}

/// 蛋白液化机可接受的食材。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protein {
    /// 生肉。
    RawMeat,
    /// 鸡蛋。
    Egg,
    /// 骨片。
    BoneShard,
    /// 鲜鱼。
    FreshFish,
}

/// 每份食材折得的蛋白液份数。
pub const LIQUEFIER_PORTIONS_PER_ITEM: u32 = 2;

/// 打 `items` 份食材得到的蛋白液份数（每份折 2 份）。
pub fn liquefy(_kind: Protein, items: u32) -> u32 {
    items.saturating_mul(LIQUEFIER_PORTIONS_PER_ITEM)
}

/// 批量注入台一次最多注入的基因位数。
pub const INJECTOR_MAX_LOCI: usize = 3;
/// 注满 3 个基因位一次消耗的载体液，单位 1/8 份（1.5 份）。
pub const INJECTOR_FULL_CARRIER_EIGHTHS: u32 = 12;
/// 批量注入比三次单注省的载体液百分比。
pub const INJECTOR_SAVING_PERCENT: u32 = 20;

/// 一次批量注入消耗的载体液（1/8 份）。说明列只给出注满 3 位的用量，
/// 注入 1 或 2 位的用量未给，返回空；超过 3 位或 0 位同样为空。
pub fn injector_carrier_eighths(loci: usize) -> Option<u32> {
    (loci == INJECTOR_MAX_LOCI).then_some(INJECTOR_FULL_CARRIER_EIGHTHS)
}

/// 三次单注合计的载体液（1/8 份）：由“批量比三次单注省 20%”反推，向上取整。
pub fn three_singles_carrier_eighths() -> u32 {
    (INJECTOR_FULL_CARRIER_EIGHTHS * 100).div_ceil(100 - INJECTOR_SAVING_PERCENT)
}

/// 锯木台出板量比手工多 25%，向下取整；`manual_planks` 为手工同量原木的出板数。
pub fn sawmill_planks(manual_planks: u32) -> u32 {
    manual_planks.saturating_mul(125) / 100
}
