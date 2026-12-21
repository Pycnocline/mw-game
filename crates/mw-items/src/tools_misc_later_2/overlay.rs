//! 只读界面数据：生成区域覆盖层、档位阶梯图、工艺流程图。

use std::collections::BTreeSet;

use super::Pos;
use crate::item::ItemId;

/// 生成区域覆盖层：返回应着色的地面格，即地面格且亮度不高于 `max_light`（含）。
/// `cells` 为（位置，亮度，是否为可生成的地面）。结果按位置排序。
pub fn spawn_overlay(cells: &[(Pos, u32, bool)], max_light: u32) -> Vec<Pos> {
    let mut out: Vec<Pos> = cells
        .iter()
        .filter(|(_, light, ground)| *ground && *light <= max_light)
        .map(|(p, _, _)| *p)
        .collect();
    out.sort();
    out
}

/// 档位阶梯图中的条目类别，按此顺序排列。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LadderKind {
    /// 主要产线。
    Production,
    /// 电力。
    Power,
    /// 存储。
    Storage,
}

/// 档位阶梯图的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LadderEntry {
    /// 档位。
    pub tier: u8,
    /// 类别。
    pub kind: LadderKind,
    /// 名称。
    pub name: String,
}

/// 按档位列出条目：档位升序，同档内按类别再按名称排序。
pub fn tier_ladder(entries: &[LadderEntry]) -> Vec<(u8, Vec<&LadderEntry>)> {
    let tiers: BTreeSet<u8> = entries.iter().map(|e| e.tier).collect();
    tiers
        .into_iter()
        .map(|t| {
            let mut row: Vec<&LadderEntry> = entries.iter().filter(|e| e.tier == t).collect();
            row.sort_by(|a, b| (a.kind, &a.name).cmp(&(b.kind, &b.name)));
            (t, row)
        })
        .collect()
}

/// 对照下一档：当前档位的下一档（`current + 1`）的全部条目；已是最高档返回空。
pub fn next_tier_requirements(entries: &[LadderEntry], current: u8) -> Vec<&LadderEntry> {
    tier_ladder(entries)
        .into_iter()
        .find(|(t, _)| *t == current + 1)
        .map(|(_, row)| row)
        .unwrap_or_default()
}

/// 工艺流程图中一个节点的输出。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepOutput {
    /// 产物。
    pub item: ItemId,
    /// 是否为副产物。
    pub byproduct: bool,
}

/// 输出的标注颜色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// 正常。
    Normal,
    /// 标红：副产物没有去处。
    Red,
}

/// 下游流程图：每个输出一个标注。副产物若不在 `consumed`（下游有消耗者的物品）里标红；主产物恒为正常。
pub fn process_marks(outputs: &[StepOutput], consumed: &BTreeSet<ItemId>) -> Vec<(ItemId, Mark)> {
    outputs
        .iter()
        .map(|o| {
            let red = o.byproduct && !consumed.contains(&o.item);
            (o.item, if red { Mark::Red } else { Mark::Normal })
        })
        .collect()
}
