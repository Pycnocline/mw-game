//! 敌对生物与中立动物的掉落表及其核对。

use super::{BONE, CHITIN, EXTERNAL_ITEMS, FAT, HIDE, MEMBRANE, WOOL};
use crate::{DataError, DropRule};

/// 掉落表所属区域。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// 地表：只掉骨与少量生皮。
    Surface,
    /// 洞穴：在地表基础上加甲壳或翼膜。
    Cave,
}

/// 单条掉落：物品 id 与是否只掉少量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drop {
    /// 物品条目 id。
    pub item: &'static str,
    /// 是否标注为“少量”，具体数量由调用方按配置决定。
    pub few: bool,
}

const fn entry(item: &'static str, few: bool) -> Drop {
    Drop { item, few }
}

const SURFACE: [Drop; 2] = [entry(BONE, false), entry(HIDE, true)];
const CAVE: [Drop; 4] = [
    entry(BONE, false),
    entry(HIDE, true),
    entry(CHITIN, false),
    entry(MEMBRANE, false),
];

/// 区域掉落表的全部条目（不含奖励袋）。
pub fn loot_table(zone: Zone) -> &'static [Drop] {
    match zone {
        Zone::Surface => &SURFACE,
        Zone::Cave => &CAVE,
    }
}

/// 敌对生物所属区域；爬行者在洞口，归洞穴表。
pub fn mob_zone(id: &str) -> Option<Zone> {
    match id {
        "base:mob_wanderer" | "base:mob_slinger" => Some(Zone::Surface),
        "base:mob_crawler" | "base:mob_lurker" | "base:mob_burrower" | "base:mob_glider" => {
            Some(Zone::Cave)
        }
        _ => None,
    }
}

/// 某个敌对生物可能掉落的物品：区域基础条目加它自己的甲壳或翼膜。
pub fn mob_drops(id: &str) -> Vec<Drop> {
    let Some(zone) = mob_zone(id) else {
        return Vec::new();
    };
    let extra = match id {
        "base:mob_crawler" => CHITIN,
        "base:mob_glider" => MEMBRANE,
        _ => "",
    };
    loot_table(zone)
        .iter()
        .filter(|d| zone == Zone::Surface || d.item == BONE || d.item == HIDE || d.item == extra)
        .copied()
        .collect()
}

/// 中立动物掉落：野猪生皮与油脂，绵羊羊毛，野兔少量生皮与骨。
pub fn fauna_drops(id: &str) -> Vec<Drop> {
    match id {
        "base:fauna_boar" => vec![entry(HIDE, false), entry(FAT, false)],
        "base:fauna_sheep" => vec![entry(WOOL, false)],
        "base:fauna_hare" => vec![entry(HIDE, true), entry(BONE, true)],
        _ => Vec::new(),
    }
}

/// 核对区域掉落表：每条目须有非战斗来源（本组之外的条目除外），且不含奖励袋。
pub fn check_loot_table(zone: Zone, rules: &[DropRule]) -> Vec<DataError> {
    let mut errors = Vec::new();
    for d in loot_table(zone) {
        if d.item.contains("reward_bag") {
            errors.push(DataError::Invalid(format!(
                "reward bag in table: {}",
                d.item
            )));
            continue;
        }
        if EXTERNAL_ITEMS.contains(&d.item) {
            continue;
        }
        let ok = rules
            .iter()
            .any(|r| r.item == d.item && r.noncombat.iter().any(|n| !n.trim().is_empty()));
        if !ok {
            errors.push(DataError::MissingAlternative(d.item.to_owned()));
        }
    }
    errors
}
