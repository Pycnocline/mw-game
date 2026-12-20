//! 基质作物与含矿蜂巢：七种金属各一个基质作物（种在对应矿块正下方第二格）和一个含矿蜂巢。
//!
//! 每次收获与每个蜂箱周期至多产出 1 碎粉；蜂巢周期的产物预算在模块加成之后生效。
//! 全部为整数运算，同样输入得到同样结果。

use crate::CropDef;
use mw_genome::{Accum, Payout, Window};

/// 基质作物每次收获、含矿蜂箱每个周期至多产出的碎粉件数。
pub const FINES_CAP_ITEMS: u32 = 1;
/// 含矿蜂巢的基础速率，千分件每周期（登记册写“约 500”，暂定）。
pub const COMB_RATE_MILLI: u32 = 500;

/// 一种金属对应的基质作物、种子、含矿蜂巢与矿块标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OreSpecies {
    /// 作物的登记标识。
    pub crop: &'static str,
    /// 种子袋的登记标识。
    pub seed: &'static str,
    /// 含矿蜂巢的登记标识。
    pub comb: &'static str,
    /// 作物正下方第二格必须放置的矿块。
    pub ore_block: &'static str,
    /// 收获物碎粉的登记标识。
    pub fines: &'static str,
    /// 作物基础速率，千分件每次收获（暂定）。
    pub rate_milli: u32,
}

macro_rules! species {
    ($m:literal, $rate:expr) => {
        OreSpecies {
            crop: concat!("base:crop_ore_", $m),
            seed: concat!("base:seed_ore_", $m),
            comb: concat!("base:comb_ore_", $m),
            ore_block: concat!("base:ore_", $m),
            fines: concat!("base:fines_", $m),
            rate_milli: $rate,
        }
    };
}

/// 七种金属的基质物种表：铁、铜、锡、铅、锌、镍、金。
pub const ORE_SPECIES: [OreSpecies; 7] = [
    species!("iron", 600),
    species!("copper", 550),
    species!("tin", 550),
    species!("lead", 500),
    species!("zinc", 500),
    species!("nickel", 450),
    species!("gold", 300),
];

/// 按作物、种子或蜂巢标识查找物种。
pub fn find_species(id: &str) -> Option<&'static OreSpecies> {
    ORE_SPECIES
        .iter()
        .find(|s| s.crop == id || s.seed == id || s.comb == id)
}

/// 生成该物种的作物定义：矿块基质、每次至多 1 碎粉。
/// 气候窗口、阶段数与阶段时长登记册未给，由调用方提供。
pub fn ore_crop_def(sp: &OreSpecies, window: Window, stages: u8, stage_ms: u32) -> CropDef {
    CropDef {
        id: sp.crop.to_owned(),
        window,
        stages,
        stage_ms,
        rate_milli: sp.rate_milli,
        produce: sp.fines.to_owned(),
        substrate: Some(sp.ore_block.to_owned()),
        cap_items: Some(FINES_CAP_ITEMS),
    }
}

/// 含矿蜂箱走完一个周期：基础速率乘模块倍率后累加，超过上限时只产出 1 件并清零余数。
/// `module_percent` 为模块合计倍率（100 表示无加成）。
pub fn comb_cycle(acc: &mut Accum, module_percent: u32) -> Payout {
    acc.add_capped(COMB_RATE_MILLI, module_percent, FINES_CAP_ITEMS)
}
