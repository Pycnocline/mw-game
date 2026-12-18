//! 配方树：从目标物品一路展开到背包里已有的东西或拿不到配方的原料，
//! 汇总要做哪些配方、各做几次、还差多少原料。只读，不改背包。

use std::collections::HashMap;

use crate::inventory::Inventory;
use crate::item::{ItemId, ItemStack};
use crate::recipe::RecipeRegistry;

/// 一份配方树的汇总。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// 要做的配方和次数，先做的排在前面。
    pub steps: Vec<(String, u32)>,
    /// 背包里没有、也没有配方可做的原料还差多少，按物品编号排序。
    pub shortfall: Vec<ItemStack>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// 展开时回到了正在展开的物品：配方互相依赖，没有首件可试制。
    Cycle(ItemId),
}

/// 做出 `count` 个 `target` 需要什么。每个物品取第一条配方（`makers` 的顺序），
/// 背包里已有的先用掉。
pub fn plan(
    recipes: &RecipeRegistry,
    inv: &Inventory,
    target: ItemId,
    count: u32,
) -> Result<Plan, PlanError> {
    let mut walk = Walk {
        recipes,
        have: HashMap::new(),
        steps: Vec::new(),
        short: HashMap::new(),
        path: Vec::new(),
        inv,
    };
    walk.need(target, count)?;
    let mut shortfall: Vec<ItemStack> = walk
        .short
        .into_iter()
        .map(|(i, n)| ItemStack::new(i, n))
        .collect();
    shortfall.sort_by_key(|s| s.item);
    Ok(Plan {
        steps: walk.steps,
        shortfall,
    })
}

struct Walk<'a> {
    recipes: &'a RecipeRegistry,
    inv: &'a Inventory,
    /// 已经从背包里划走的数量。
    have: HashMap<ItemId, u32>,
    steps: Vec<(String, u32)>,
    short: HashMap<ItemId, u32>,
    path: Vec<ItemId>,
}

impl Walk<'_> {
    fn need(&mut self, item: ItemId, n: u32) -> Result<(), PlanError> {
        let used = self.have.entry(item).or_insert(0);
        let take = n.min(self.inv.count(item).saturating_sub(*used));
        *used += take;
        let rest = n - take;
        if rest == 0 {
            return Ok(());
        }
        if self.path.contains(&item) {
            return Err(PlanError::Cycle(item));
        }
        let Some(recipe) = self.recipes.makers(item).into_iter().next() else {
            *self.short.entry(item).or_insert(0) += rest;
            return Ok(());
        };
        let runs = rest.div_ceil(recipe.output.count.max(1));
        self.path.push(item);
        for ing in recipe.ingredients() {
            self.need(ing.item, ing.count * runs)?;
        }
        self.path.pop();
        self.steps.push((recipe.id.clone(), runs));
        Ok(())
    }
}
