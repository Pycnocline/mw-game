//! 基础材料手工指定的谐谱（设计 essence-research.md：每种不超过 3 项，总量不超过 8）。
//! 暂定值，待平衡；加工品按配方推导的谐谱还没接。键是物品标识去掉 `base:` 前缀。

use mw_magic::{Essence, Spectrum};

/// 物品（不带 `base:`）的基础谐谱；没有登记的为 `None`。
pub(crate) fn base_spectrum(item: &str) -> Option<Spectrum> {
    let (_, parts) = BASE_SPECTRA.iter().find(|(k, _)| *k == item)?;
    let mut s = Spectrum::default();
    for (e, n) in *parts {
        s[Essence::from_key(e)?] = *n;
    }
    Some(s)
}

pub(crate) const BASE_SPECTRA: &[(&str, &[(&str, u32)])] = &[
    ("stone", &[("rigid", 4)]),
    ("cobble", &[("rigid", 4), ("silt", 1)]),
    ("dirt", &[("silt", 4), ("decay", 3)]),
    ("sand", &[("silt", 4), ("flow", 2)]),
    ("gravel", &[("silt", 3), ("rigid", 4)]),
    ("clay", &[("silt", 4), ("flow", 3)]),
    ("glass", &[("cast", 4), ("flow", 4)]),
    ("brick", &[("heat", 4), ("rigid", 4)]),
    ("coal", &[("heat", 6), ("ash", 2)]),
    ("charcoal", &[("heat", 6), ("ash", 2)]),
    ("sulfur", &[("heat", 7), ("decay", 1)]),
    ("ingot_solder", &[("cast", 4), ("heat", 4)]),
    ("quartz", &[("rigid", 8)]),
    ("ice", &[("flow", 6), ("rigid", 2)]),
    ("log", &[("tough", 4), ("flow", 4)]),
    ("plank", &[("tough", 3), ("cast", 1)]),
    ("leaves", &[("flow", 4), ("decay", 4)]),
    ("sapling", &[("flow", 4), ("tough", 2)]),
    ("snow", &[("flow", 7)]),
    ("bone", &[("decay", 6), ("tough", 2)]),
    ("wool", &[("tough", 6), ("flow", 2)]),
    ("resin", &[("tough", 4), ("flow", 2), ("decay", 2)]),
    ("salt", &[("rigid", 2), ("rust", 4)]),
    ("iron_ore", &[("rigid", 4), ("rust", 4)]),
    ("copper_ore", &[("cast", 4), ("rust", 3)]),
    ("tin_ore", &[("cast", 4), ("rust", 3)]),
    ("zinc_ore", &[("cast", 3), ("rust", 3)]),
    ("nickel_ore", &[("tough", 4), ("rust", 3)]),
    ("iron_ingot", &[("rigid", 4), ("cast", 4)]),
    ("ingot_copper", &[("cast", 5), ("heat", 2)]),
    ("ingot_tin", &[("cast", 6), ("heat", 2)]),
    ("ingot_bronze", &[("cast", 6), ("tough", 2)]),
    ("ingot_brass", &[("cast", 6), ("flow", 2)]),
    ("ingot_steel", &[("rigid", 4), ("cast", 4)]),
];
