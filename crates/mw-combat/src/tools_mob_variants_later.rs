//! 敌对生物变种后期组：八种变种特性、沙地与冰原的地区变种、变种的档位范围。
//!
//! 全部为整数与有序表运算，不读墙钟；同样输入得到同样结果。
//! 与既有 [`crate::MobTable`] 的能力变种配合：特性叠在已有变种上，每种生物只取 1 个。

use crate::{Ability, MobKind, MobTable};
use std::collections::BTreeMap;

/// 每种敌对生物最多取的特性个数。
pub const TRAITS_PER_MOB: usize = 1;
/// 能力变种的档位跨度：从基础生物档位起，共 `TIER_SPAN + 1` 档。
pub const TIER_SPAN: u8 = 2;

/// 叠在能力变种上的特性，不新增模型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trait {
    /// 披甲。
    Armored,
    /// 巨型。
    Giant,
    /// 迷你。
    Mini,
    /// 育雏。
    Brood,
    /// 结网。
    Web,
    /// 毒性。
    Toxic,
    /// 分裂。
    Splitting,
    /// 震地。
    Quake,
}

impl Trait {
    /// 全部特性，按登记顺序。
    pub const ALL: [Trait; 8] = [
        Trait::Armored,
        Trait::Giant,
        Trait::Mini,
        Trait::Brood,
        Trait::Web,
        Trait::Toxic,
        Trait::Splitting,
        Trait::Quake,
    ];

    /// 数据里的键名，即 `base:variant_<键名>` 的后缀。
    pub fn key(self) -> &'static str {
        match self {
            Trait::Armored => "armored",
            Trait::Giant => "giant",
            Trait::Mini => "mini",
            Trait::Brood => "brood",
            Trait::Web => "web",
            Trait::Toxic => "toxic",
            Trait::Splitting => "splitting",
            Trait::Quake => "quake",
        }
    }

    /// 全局标识。
    pub fn id(self) -> String {
        format!("base:variant_{}", self.key())
    }

    /// 按键名或全局标识解析；八种之外返回 `None`。
    pub fn parse(text: &str) -> Option<Trait> {
        let key = text.strip_prefix("base:variant_").unwrap_or(text);
        Trait::ALL.into_iter().find(|t| t.key() == key)
    }
}

/// 地区变种所在的地区。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Biome {
    /// 沙地。
    Desert,
    /// 冰原。
    Frost,
}

impl Biome {
    /// 数据里的键名，即 `base:variant_biome_<键名>` 的后缀。
    pub fn key(self) -> &'static str {
        match self {
            Biome::Desert => "desert",
            Biome::Frost => "frost",
        }
    }

    /// 全局标识。
    pub fn id(self) -> String {
        format!("base:variant_biome_{}", self.key())
    }
}

/// 能力变种可出现的区域档位范围（含两端）：基础生物档位起共 3 档。
pub fn variant_tier_range(kind: &MobKind) -> (u8, u8) {
    (kind.tier, kind.tier.saturating_add(TIER_SPAN))
}

/// 区域档位是否落在该生物能力变种的档位范围内。
pub fn variant_in_region(kind: &MobKind, region_tier: u8) -> bool {
    let (lo, hi) = variant_tier_range(kind);
    (lo..=hi).contains(&region_tier)
}

/// 分配特性失败的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssignError {
    /// 不是表里登记的敌对生物。
    UnknownMob(String),
    /// 这种生物已取了特性，每个生物只取 1 个。
    AlreadyHasTrait(String),
}

/// 一个能力变种叠上特性与地区替换后的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantSpec {
    /// 能力变种的标识。
    pub variant: String,
    /// 变种的能力，替换不改变它。
    pub ability: Ability,
    /// 叠加的特性。
    pub trait_: Option<Trait>,
    /// 当前所在的地区变种；没有则为基础变种。
    pub biome: Option<Biome>,
    /// 外观键；基础变种没有单独外观。
    pub appearance: Option<String>,
    /// 掉落表所属的生物，地区替换不改变它。
    pub drops_from: String,
}

/// 地区变种的替换内容，由调用方按数据提供。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BiomeSwap {
    /// 替换发生的地区。
    pub biome: Biome,
    /// 替换后的外观键。
    pub appearance: String,
    /// 替换后的特性；`None` 表示沿用原特性。
    pub trait_: Option<Trait>,
}

/// 每种敌对生物取到的特性。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TraitBoard {
    picked: BTreeMap<String, Trait>,
}

impl TraitBoard {
    /// 给一种敌对生物取一个特性；该生物必须在表中，且只能取 1 个。
    pub fn assign(&mut self, table: &MobTable, mob: &str, t: Trait) -> Result<(), AssignError> {
        if table.kind(mob).is_none() {
            return Err(AssignError::UnknownMob(mob.to_owned()));
        }
        if self.picked.contains_key(mob) {
            return Err(AssignError::AlreadyHasTrait(mob.to_owned()));
        }
        self.picked.insert(mob.to_owned(), t);
        Ok(())
    }

    /// 一种生物取到的特性。
    pub fn trait_of(&self, mob: &str) -> Option<Trait> {
        self.picked.get(mob).copied()
    }

    /// 把能力变种叠上所属生物的特性；变种不在表里返回 `None`。
    pub fn spec(&self, table: &MobTable, variant: &str) -> Option<VariantSpec> {
        let (kind, v) = table
            .kinds
            .iter()
            .find_map(|k| k.variants.iter().find(|v| v.id == variant).map(|v| (k, v)))?;
        Some(VariantSpec {
            variant: v.id.clone(),
            ability: v.ability,
            trait_: self.trait_of(&kind.id),
            biome: None,
            appearance: None,
            drops_from: kind.id.clone(),
        })
    }
}

/// 在沙地或冰原替换基础变种：换外观与特性，能力和掉落表不变。
pub fn apply_biome(spec: &VariantSpec, swap: &BiomeSwap) -> VariantSpec {
    VariantSpec {
        trait_: swap.trait_.or(spec.trait_),
        biome: Some(swap.biome),
        appearance: Some(swap.appearance.clone()),
        ..spec.clone()
    }
}
