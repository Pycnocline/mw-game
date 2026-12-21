//! 掉落与概率页、生物图鉴。

use std::collections::{BTreeMap, BTreeSet};

/// 图鉴与成就并列，但不发属性：恒为假，接线侧不得据此加属性。
pub const BESTIARY_GRANTS_STATS: bool = false;

/// 掉落的限定条件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropCondition {
    /// 无限定。
    Always,
    /// 仅限某地区（地区标识）。
    Region(String),
    /// 仅限夜晚。
    NightOnly,
}

/// 掉落表中的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropEntry {
    /// 掉落物标识。
    pub item: String,
    /// 掉落概率，千分数。
    pub per_mille: u32,
    /// 限定条件。
    pub condition: DropCondition,
}

/// 掉落页上的一行显示：条目加“当前是否满足限定条件”。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropRow {
    /// 对应的掉落条目。
    pub entry: DropEntry,
    /// 在当前地区与时间下是否满足限定条件。
    pub active: bool,
}

/// 掉落与概率页：首次击败（`kills >= 1`）后解锁，之前返回 `None`。
/// 解锁后列出全部条目，`active` 标明当前地区与昼夜下是否生效。
pub fn drop_page(
    kills: u32,
    drops: &[DropEntry],
    region: &str,
    is_night: bool,
) -> Option<Vec<DropRow>> {
    if kills == 0 {
        return None;
    }
    Some(
        drops
            .iter()
            .map(|d| DropRow {
                active: match &d.condition {
                    DropCondition::Always => true,
                    DropCondition::Region(r) => r == region,
                    DropCondition::NightOnly => is_night,
                },
                entry: d.clone(),
            })
            .collect(),
    )
}

#[derive(Clone, Debug, Default)]
struct Record {
    kills: u32,
    variants: BTreeSet<String>,
    traits: BTreeSet<String>,
}

/// 打开图鉴条目时看到的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BestiaryView {
    /// 已击败次数；为 0 表示只遇见过。
    pub kills: u32,
    /// 已记录的变种，按字典序。
    pub variants: Vec<String>,
    /// 已记录的词条，按字典序。
    pub traits: Vec<String>,
    /// 掉落页是否可看（首次击败后）。
    pub drops_visible: bool,
}

/// 生物图鉴：按生物标识逐条记录“已遇见”与“已击败”。
#[derive(Clone, Debug, Default)]
pub struct Bestiary {
    records: BTreeMap<String, Record>,
}

impl Bestiary {
    /// 记录遇见某生物（可附变种与词条）；已有条目只补充。
    pub fn meet(&mut self, mob: &str, variant: Option<&str>, traits: &[&str]) {
        let r = self.records.entry(mob.to_owned()).or_default();
        r.variants.extend(variant.map(str::to_owned));
        r.traits.extend(traits.iter().map(|t| (*t).to_owned()));
    }

    /// 记录击败一次；未遇见过的生物同时记为已遇见。
    pub fn defeat(&mut self, mob: &str) {
        let r = self.records.entry(mob.to_owned()).or_default();
        r.kills = r.kills.saturating_add(1);
    }

    /// 已记录的生物标识，按字典序。
    pub fn listed(&self) -> Vec<&str> {
        self.records.keys().map(String::as_str).collect()
    }

    /// 打开一条记录；没遇见过的返回 `None`。
    pub fn open(&self, mob: &str) -> Option<BestiaryView> {
        let r = self.records.get(mob)?;
        Some(BestiaryView {
            kills: r.kills,
            variants: r.variants.iter().cloned().collect(),
            traits: r.traits.iter().cloned().collect(),
            drops_visible: r.kills > 0,
        })
    }

    /// 进度：(已遇见种数, 已击败种数)。
    pub fn progress(&self) -> (u32, u32) {
        let seen = self.records.len() as u32;
        let slain = self.records.values().filter(|r| r.kills > 0).count() as u32;
        (seen, slain)
    }
}
