//! 发生器种类：吃什么、每件多少能量、最大功率。
//!
//! 能量与功率取自 `mw-magic::magic_flower_mana_network`（及后续批）；灰渣炉每件能量与温差桩的冷热温度
//! 设计未给，暂定待平衡。

use mw_magic::magic_flower_mana_network as rules;
use mw_magic::magic_flower_mana_network_later as later;

/// 灰渣炉每件石粉或尾砂的能量（暂定待平衡）。
pub const ASH_ENERGY: u64 = 16;
/// 衰谐堆炉内至多存的谐质（暂定待平衡）。
pub const DECAY_CAP: u32 = 16;
/// 其余发生器炉内至多放的燃料件数。
pub const GENERATOR_FUEL_CAP: u32 = 64;
/// 温差桩认的冷热方块与温度（暂定待平衡）。
const TEMPERATURES: [(&str, u64); 3] = [("base:lava", 1000), ("base:water", 100), ("base:ice", 0)];

const ASH_FUEL: &[&str] = &["powder_stone", "stone_powder", "tailings"];
const CHAFF_FUEL: &[&str] = &["straw", "bran"];
const SLAG_FUEL: &[&str] = &["slag"];
const COMPOST_FUEL: &[&str] = &["organic_waste"];
const LEAF_FUEL: &[&str] = &[
    "leaves",
    "leaves_fruit",
    "leaves_nut",
    "leaves_resin",
    "leaves_maple",
    "leaves_citrus",
    "leaves_palm",
    "leaves_frost",
    "leaves_giant",
    "sapling",
    "sapling_oak",
    "sapling_birch",
    "sapling_pine",
    "sapling_fruit",
    "sapling_nut",
    "sapling_resin",
    "sapling_maple",
    "sapling_citrus",
    "sapling_palm",
    "sapling_frost",
    "sapling_giant",
    "sapling_steam",
    "harmony_wood_sapling",
];

/// 发生器种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneratorKind {
    /// 灰渣炉。
    Ash,
    /// 秸秆炉。
    Chaff,
    /// 熔渣堆。
    Slag,
    /// 腐料炉。
    Compost,
    /// 落叶炉。
    Leaf,
    /// 衰谐堆。
    Decay,
    /// 温差桩。
    Thermal,
}

impl GeneratorKind {
    /// 全部种类，顺序即存档编号。
    pub const ALL: [Self; 7] = [
        Self::Ash,
        Self::Chaff,
        Self::Slag,
        Self::Compost,
        Self::Leaf,
        Self::Decay,
        Self::Thermal,
    ];

    /// 放置参数与本地化键。
    pub fn key(self) -> &'static str {
        match self {
            Self::Ash => "ash",
            Self::Chaff => "chaff",
            Self::Slag => "slag",
            Self::Compost => "compost",
            Self::Leaf => "leaf",
            Self::Decay => "decay",
            Self::Thermal => "thermal",
        }
    }

    /// 收哪些燃料物品（不带 `base:`）。衰谐堆吃谐质、温差桩不吃料，都为空。
    pub fn fuels(self) -> &'static [&'static str] {
        match self {
            Self::Ash => ASH_FUEL,
            Self::Chaff => CHAFF_FUEL,
            Self::Slag => SLAG_FUEL,
            Self::Compost => COMPOST_FUEL,
            Self::Leaf => LEAF_FUEL,
            Self::Decay | Self::Thermal => &[],
        }
    }

    /// 一件（一谐）燃料的能量。
    pub fn energy_per_item(self) -> u64 {
        match self {
            Self::Ash => ASH_ENERGY,
            Self::Chaff => rules::CHAFF_ENERGY,
            Self::Slag => rules::SLAG_ENERGY,
            Self::Compost => later::COMPOST_ENERGY,
            Self::Leaf => later::LEAF_ENERGY,
            Self::Decay => rules::DECAY_ENERGY,
            Self::Thermal => 0,
        }
    }

    /// 烧料发生器的最大功率；温差桩按冷热另算。
    pub fn rated_output(self) -> u64 {
        match self {
            Self::Ash => rules::ASH_BURNER_OUT,
            Self::Leaf => later::LEAF_ENERGY * u64::from(later::LEAF_PER_S),
            Self::Thermal => 0,
            _ => self.energy_per_item() * rules::MAX_ITEMS_PER_S,
        }
    }
}

/// 邻格方块名算出的温差功率：最热与最冷的流体之差，缺任一侧为 0。
pub(crate) fn thermal_output(neighbours: &[String]) -> u64 {
    let found: Vec<u64> = neighbours
        .iter()
        .filter_map(|n| TEMPERATURES.iter().find(|t| t.0 == n).map(|t| t.1))
        .collect();
    let (Some(&hot), Some(&cold)) = (found.iter().max(), found.iter().min()) else {
        return 0;
    };
    rules::thermal_pile_milli(hot, cold, 1000) / 1000
}
