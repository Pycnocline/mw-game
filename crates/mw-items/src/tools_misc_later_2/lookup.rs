//! 只读查询数据：配方一键填充、用途查询、物品标签与燃烧时间、掉落查询。

use crate::inventory::Inventory;
use crate::item::{ItemId, ItemStack};
use crate::lookup::{used_for, Availability};
use crate::recipe::{Kind, Recipe, RecipeRegistry};

/// 合成格或输入的一格填充。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fill {
    /// 要填的物品。
    pub item: ItemId,
    /// 该格需要的数量（格子配方每格 1）。
    pub need: u32,
    /// 背包材料不够时为真，界面显示红框。
    pub red: bool,
}

/// 点击配方一键填充：按配方的格子顺序逐格扣除背包里的材料；某格需要的数量背包剩余不足时标红，
/// 且不再扣除。有序配方只含非空格，设备加工配方每种输入一格。
pub fn fill_plan(recipe: &Recipe, inv: &Inventory) -> Vec<Fill> {
    let needs: Vec<(ItemId, u32)> = match &recipe.kind {
        Kind::Shaped { cells, .. } => cells.iter().flatten().map(|&i| (i, 1)).collect(),
        Kind::Shapeless(items) => items.iter().map(|&i| (i, 1)).collect(),
        Kind::Process { inputs, .. } => inputs.iter().map(|s| (s.item, s.count)).collect(),
    };
    let mut left: Vec<(ItemId, u32)> = Vec::new();
    needs
        .into_iter()
        .map(|(item, need)| {
            let idx = left
                .iter()
                .position(|(i, _)| *i == item)
                .unwrap_or_else(|| {
                    left.push((item, inv.count(item)));
                    left.len() - 1
                });
            let red = left[idx].1 < need;
            if !red {
                left[idx].1 -= need;
            }
            Fill { item, need, red }
        })
        .collect()
}

/// 用途查询：反查物品参与的配方；已解锁的排在前面，同组内保持既有的“可做/缺料少”顺序。
pub fn usage_sorted<'a>(
    recipes: &'a RecipeRegistry,
    item: ItemId,
    inv: &Inventory,
    unlocked: &dyn Fn(&Recipe) -> bool,
) -> Vec<(&'a Recipe, Availability, bool)> {
    let mut list: Vec<_> = used_for(recipes, item, inv)
        .into_iter()
        .map(|(r, a)| (r, a, unlocked(r)))
        .collect();
    list.sort_by_key(|(_, _, u)| !*u);
    list
}

/// 提示栏显示的物品标签与燃烧时长。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagInfo {
    /// 通用标签，去重并排序。
    pub tags: Vec<String>,
    /// 燃烧时长，游戏毫秒；不可燃为 `None`。
    pub burn_ms: Option<u32>,
}

impl TagInfo {
    /// 燃烧时长的整秒数（向下取整）。
    pub fn burn_seconds(&self) -> Option<u32> {
        self.burn_ms.map(|ms| ms / 1000)
    }
}

/// 汇总提示栏信息；没有标签也不可燃时返回 `None`（不显示这一行）。
pub fn tag_info(tags: &[&str], burn_ms: Option<u32>) -> Option<TagInfo> {
    let mut t: Vec<String> = tags.iter().map(|s| (*s).to_owned()).collect();
    t.sort();
    t.dedup();
    (!t.is_empty() || burn_ms.is_some()).then_some(TagInfo { tags: t, burn_ms })
}

/// 掉落来源类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LootSource {
    /// 生物。
    Mob,
    /// 宝库。
    Vault,
    /// 奖励袋。
    RewardBag,
}

/// 一张掉落表：来源类别、名称、（物品堆, 权重）列表。
type LootTable = (LootSource, String, Vec<(ItemStack, u32)>);

/// 掉落查询簿：只读，按来源类别与名称查看掉落物与权重。
#[derive(Clone, Debug, Default)]
pub struct LootBook {
    tables: Vec<LootTable>,
}

impl LootBook {
    /// 登记一张掉落表（物品堆与权重）。
    pub fn add(&mut self, source: LootSource, name: &str, drops: Vec<(ItemStack, u32)>) {
        self.tables.push((source, name.to_owned(), drops));
    }

    /// 查看某来源的掉落与概率：每项概率以千分比给出，等于 `权重 × 1000 ÷ 总权重` 向下取整；
    /// 没有这张表返回 `None`。
    pub fn odds_permille(&self, source: LootSource, name: &str) -> Option<Vec<(ItemStack, u32)>> {
        let (_, _, drops) = self
            .tables
            .iter()
            .find(|(s, n, _)| *s == source && n == name)?;
        let total: u32 = drops.iter().map(|(_, w)| w).sum();
        Some(
            drops
                .iter()
                .map(|(s, w)| (*s, (w * 1000).checked_div(total).unwrap_or(0)))
                .collect(),
        )
    }
}
