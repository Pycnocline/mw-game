//! 后期种子袋规则：二十种后期作物的种子袋、性状校验、来源与种下。
//!
//! 袋上携带长势、结实、抗性三项性状（0–15），种下时原样交给 `Plot`。
//! 各来源的掉落概率登记册未给，本模块只记录“有哪些来源”。
//! 全部为整数运算，同样输入得到同样结果。

use crate::{CropTable, Plot, Traits, TRAIT_MAX};

/// 本组 20 种种子对应的作物键，`base:seed_<键>` 种下得 `base:crop_<键>`。
pub const SEED_KEYS: [&str; 20] = [
    "coffee", "tea", "hops", "grape", "cane", "flax", "bamboo", "cactus", "glowcap", "cocoa",
    "peanut", "cucumber", "garlic", "leek", "beet", "barley", "cotton", "sunseed", "herb",
    "shroom",
];

/// 种子袋的获得来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedSource {
    /// 野生菜园偶得。
    WildGarden,
    /// 由取种机取得。
    SeedExtractor,
    /// 割草偶得。
    GrassCut,
}

impl SeedSource {
    /// 分片 `fields.source` 里使用的标签。
    pub fn tag(self) -> &'static str {
        match self {
            Self::WildGarden => "wild_garden",
            Self::SeedExtractor => "seed_extractor",
            Self::GrassCut => "grass_cut",
        }
    }
}

const FROM_GARDEN_OR_EXTRACTOR: [SeedSource; 2] =
    [SeedSource::WildGarden, SeedSource::SeedExtractor];
const FROM_GRASS_OR_GARDEN: [SeedSource; 2] = [SeedSource::GrassCut, SeedSource::WildGarden];

/// 某种作物种子的来源：前 13 种（咖啡至蒜）为野生菜园或取种机，后 7 种（葱至菇）为割草或野生菜园；
/// 不在本组返回空。
pub fn seed_sources(key: &str) -> Option<&'static [SeedSource]> {
    let i = SEED_KEYS.iter().position(|k| *k == key)?;
    Some(if i < 13 {
        &FROM_GARDEN_OR_EXTRACTOR
    } else {
        &FROM_GRASS_OR_GARDEN
    })
}

/// 本组的种子袋：作物键加三项性状。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeedBag {
    /// 作物键，必为 `SEED_KEYS` 之一。
    pub key: &'static str,
    /// 袋上携带的性状，每项不超过 15。
    pub traits: Traits,
}

impl SeedBag {
    /// 种子袋的物品标识。
    pub fn item(&self) -> String {
        format!("base:seed_{}", self.key)
    }
    /// 种下后作物的登记标识。
    pub fn crop(&self) -> String {
        format!("base:crop_{}", self.key)
    }
}

/// 由作物键与性状得到种子袋；键不在本组或任一性状超过 15 时报错。
pub fn seed_bag(key: &str, traits: Traits) -> Result<SeedBag, String> {
    let key = SEED_KEYS
        .iter()
        .copied()
        .find(|k| *k == key)
        .ok_or_else(|| format!("not a later seed key: {key}"))?;
    if traits.growth.max(traits.fruit).max(traits.resist) > TRAIT_MAX {
        return Err(format!("trait above {TRAIT_MAX}"));
    }
    Ok(SeedBag { key, traits })
}

/// 由种子物品标识与性状得到种子袋；标识不属于本组时报错。
pub fn seed_bag_from_item(item: &str, traits: Traits) -> Result<SeedBag, String> {
    let key = item
        .strip_prefix("base:seed_")
        .ok_or_else(|| format!("not a seed item: {item}"))?;
    seed_bag(key, traits)
}

/// 把种子袋种下：作物须在作物表里，性状原样带入地块；表里没有该作物时返回空。
pub fn plant_bag(table: &CropTable, bag: &SeedBag, now_ms: u64) -> Option<Plot> {
    let idx = table.index(&bag.crop())?;
    Some(Plot::plant(idx, bag.traits, now_ms))
}
