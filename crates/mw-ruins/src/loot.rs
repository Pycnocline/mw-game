use crate::{Rolls, RuinPlan};
use std::collections::BTreeSet;

const SCRAP: [&str; 6] = [
    "base:item_ruin_scrap_gear",
    "base:item_ruin_scrap_motor",
    "base:item_ruin_scrap_board",
    "base:item_ruin_scrap_coil",
    "base:item_ruin_scrap_valve",
    "base:item_ruin_scrap_casing",
];
const ARCHIVE: [&str; 4] = [
    "base:ruin_archive",
    "base:ruin_archive",
    "base:ruin_archive_far",
    "base:ruin_archive_deep",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LootStack {
    pub item: &'static str,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LootCfg {
    pub outer_ore: &'static [&'static str],
}

impl Default for LootCfg {
    fn default() -> Self {
        Self {
            outer_ore: &["base:ore_titanium"],
        }
    }
}

fn add(stacks: &mut Vec<LootStack>, item: &'static str, count: u32) {
    if let Some(stack) = stacks.iter_mut().find(|s| s.item == item) {
        stack.count += count;
    } else {
        stacks.push(LootStack { item, count });
    }
}

/// 箱号 0 或 1。只有 0 号箱有档案；同物品按首次出现的顺序合并。
pub fn chest_loot(
    p: &RuinPlan,
    r: &dyn Rolls,
    layer: u8,
    chest: u8,
    cfg: &LootCfg,
) -> Vec<LootStack> {
    if !(1..=4).contains(&layer) || chest > 1 {
        return vec![];
    }
    let roll =
        |slot| usize::from(r.roll(0x5255_0300 + slot, p.id as i64, layer.into(), chest.into()));
    let k = usize::from(layer - 1);
    let mut stacks = vec![];
    let count = [2, 3, 3, 4][k] + roll(0) % 3;
    let choices = if layer == 1 { 3 } else { 6 };
    for i in 0..count {
        add(&mut stacks, SCRAP[roll(1 + i as u32) % choices], 1);
    }
    if layer == 4 && !cfg.outer_ore.is_empty() {
        add(
            &mut stacks,
            cfg.outer_ore[roll(8) % cfg.outer_ore.len()],
            4 + (roll(9) % 9) as u32,
        );
    }
    if chest == 0 {
        add(&mut stacks, ARCHIVE[k], 1);
    }
    stacks
}

/// 验证每一种可能出现的物品（包括档案）。空矿表无法满足第四层的保底。
pub fn validate_loot(cfg: &LootCfg, has_recipe: &dyn Fn(&str) -> bool) -> Vec<String> {
    let ids: BTreeSet<_> = SCRAP
        .into_iter()
        .chain(ARCHIVE)
        .chain(cfg.outer_ore.iter().copied())
        .collect();
    let mut errors: Vec<_> = ids
        .into_iter()
        .filter(|id| !has_recipe(id))
        .map(|id| format!("无正常来源：{id}"))
        .collect();
    if cfg.outer_ore.is_empty() {
        errors.push("第 4 层外域原矿表为空".into());
    }
    errors
}
