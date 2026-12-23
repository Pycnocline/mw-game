//! 词条共鸣（纯函数实时推导，零额外落盘字段）。

use crate::types::EnchantEntry;

/// 8 组预设词条共鸣标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SynergyId {
    /// 熔核直收：`auto_smelt` + `magnet_pull`（工具单件）。
    MoltenMagnet,
    /// 整脉剥离：`vein_chain` + `silk_shape`（工具单件）。
    VeinSilk,
    /// 霜焰步法：`frost_stride` + `magma_walk`（靴子单件）。
    FrostMagma,
    /// 借风滑翔：`gale_step` + `feather_drop`（靴子或护甲跨部位）。
    WindGlide,
    /// 回响蓄势：`echo_strike` + `kinetic_dash`（武器单件）。
    EchoDash,
    /// 荆棘震荡：`thorn_shell` + `shock_ward`（护甲跨部位）。
    ThornShock,
    /// 地脉续航：`dig_mend` + `soul_anchor`（工具单件）。
    EarthMend,
    /// 工匠节拍：`area_work` + `quick_hand`（工具单件）。
    ArtisanBeat,
}

/// 单组词条共鸣的静态定义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SynergyDef {
    /// 共鸣枚举标识。
    pub id: SynergyId,
    /// 中文显示名。
    pub name: &'static str,
    /// 所需第一条词条 ID。
    pub first: &'static str,
    /// 所需第二条词条 ID。
    pub second: &'static str,
    /// 是否允许跨多件已穿戴护甲触发。
    pub cross_armor: bool,
}

/// 全部 8 组词条共鸣定义（均不含彼此互斥词条）。
pub const SYNERGIES: &[SynergyDef] = &[
    SynergyDef {
        id: SynergyId::MoltenMagnet,
        name: "熔核直收",
        first: "auto_smelt",
        second: "magnet_pull",
        cross_armor: false,
    },
    SynergyDef {
        id: SynergyId::VeinSilk,
        name: "整脉剥离",
        first: "vein_chain",
        second: "silk_shape",
        cross_armor: false,
    },
    SynergyDef {
        id: SynergyId::FrostMagma,
        name: "霜焰步法",
        first: "frost_stride",
        second: "magma_walk",
        cross_armor: false,
    },
    SynergyDef {
        id: SynergyId::WindGlide,
        name: "借风滑翔",
        first: "gale_step",
        second: "feather_drop",
        cross_armor: true,
    },
    SynergyDef {
        id: SynergyId::EchoDash,
        name: "回响蓄势",
        first: "echo_strike",
        second: "kinetic_dash",
        cross_armor: false,
    },
    SynergyDef {
        id: SynergyId::ThornShock,
        name: "荆棘震荡",
        first: "thorn_shell",
        second: "shock_ward",
        cross_armor: true,
    },
    SynergyDef {
        id: SynergyId::EarthMend,
        name: "地脉续航",
        first: "dig_mend",
        second: "soul_anchor",
        cross_armor: false,
    },
    SynergyDef {
        id: SynergyId::ArtisanBeat,
        name: "工匠节拍",
        first: "area_work",
        second: "quick_hand",
        cross_armor: false,
    },
];

/// 从单件装备的词条列表推导激活的共鸣。
pub fn active_synergies(entries: &[EnchantEntry]) -> Vec<SynergyId> {
    let has = |id: &str| entries.iter().any(|e| e.id == id && e.level > 0);
    SYNERGIES
        .iter()
        .filter(|s| has(s.first) && has(s.second))
        .map(|s| s.id)
        .collect()
}

/// 从单件或多件装备（如已穿戴的四件护甲）联合推导激活的共鸣。
///
/// 非 `cross_armor` 的共鸣仍要求同一件装备同时持有两条词条。
pub fn active_synergies_across(sets: &[&[EnchantEntry]]) -> Vec<SynergyId> {
    let any_has = |id: &str| {
        sets.iter()
            .any(|entries| entries.iter().any(|e| e.id == id && e.level > 0))
    };
    let same_item = |a: &str, b: &str| {
        sets.iter().any(|entries| {
            entries.iter().any(|e| e.id == a && e.level > 0)
                && entries.iter().any(|e| e.id == b && e.level > 0)
        })
    };
    SYNERGIES
        .iter()
        .filter(|s| {
            if s.cross_armor {
                any_has(s.first) && any_has(s.second)
            } else {
                same_item(s.first, s.second)
            }
        })
        .map(|s| s.id)
        .collect()
}

/// 判断共鸣列表是否包含指定共鸣。
pub fn has_synergy(list: &[SynergyId], id: SynergyId) -> bool {
    list.contains(&id)
}
