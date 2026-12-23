//! 恒星熔炉用到的宿主编号与暂定配方。

use mw_endgame::star_forge::Bay;

/// 一批熔炼时长（暂定）。
pub const BATCH_MS: u32 = 10_000;
/// 熔炼要求的核温（设计篇 L14）。
pub const SMELT_TEMP: u32 = 7_000;
/// 一批熔融金属、等离子或它的原料气的量，毫升（暂定，与熔化炉一锭 100 一致）。
pub const BATCH_ML: u32 = 100;

/// 熔炼舱收的料与做出的锭（暂定）。矿石做出的热锭与冶炼炉的现有热锭表一致；
/// 催化合金锭重熔成星熔合金锭。
pub const STAR_FORGE_SMELT: [(&str, &str); 3] = [
    ("iron_ore", "hot_iron_ingot"),
    ("copper_ore", "hot_copper_ingot"),
    ("catalyst_alloy_ingot", "stellar_alloy_ingot"),
];
/// 熔融舱收的矿与做出的熔融金属（暂定）。
const MELT: [(&str, &str); 2] = [("iron_ore", "molten_iron"), ("copper_ore", "molten_copper")];
/// 等离子舱的原料气与产物（暂定，等离子流进来前先用现有流体）。
const PLASMA: (&str, &str) = ("hydrogen", "hot_plasma");

/// 宿主编号：燃料与三种舱的配方。
#[derive(Clone, Default)]
pub struct StarForgeIds {
    pub(crate) fuel: Option<u32>,
    /// 矿石物品 → 热锭物品。
    pub(crate) smelt: Vec<(u32, u32)>,
    /// 矿石物品 → 熔融金属流体。
    pub(crate) melt: Vec<(u32, u32)>,
    /// 原料气流体 → 等离子流体。
    pub(crate) plasma: Option<(u32, u32)>,
}

impl StarForgeIds {
    /// 把稳定键换成宿主里的物品编号与流体编号。
    pub fn resolve(
        item: impl Fn(&str) -> Option<u32>,
        fluid: impl Fn(&str) -> Option<u32>,
    ) -> Self {
        Self {
            fuel: item("star_core_fuel"),
            smelt: STAR_FORGE_SMELT
                .iter()
                .filter_map(|&(ore, hot)| Some((item(ore)?, item(hot)?)))
                .collect(),
            melt: MELT
                .iter()
                .filter_map(|&(ore, out)| Some((item(ore)?, fluid(out)?)))
                .collect(),
            plasma: fluid(PLASMA.0).zip(fluid(PLASMA.1)),
        }
    }

    /// 某种舱收矿时认的配方表。
    pub(crate) fn ores(&self, bay: Bay) -> &[(u32, u32)] {
        match bay {
            Bay::Smelt => &self.smelt,
            Bay::Melt => &self.melt,
            Bay::Plasma => &[],
        }
    }
}
