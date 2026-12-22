//! 自动选料的两类标记：默认配方优先做，手动配方从不自动做。
use std::collections::BTreeSet;

/// 默认配方的编号：输出物品命中 `mw_content::DefaultRecipes` 的配方，编号即配方表序号。
pub(super) fn default_ids(
    items: &mw_items::ItemRegistry,
    recipes: &mw_items::RecipeRegistry,
) -> Result<BTreeSet<u32>, String> {
    let marks = mw_content::DefaultRecipes::builtin()?;
    Ok(recipes
        .all()
        .iter()
        .enumerate()
        .filter(|(_, r)| marks.is_default_output(&items.get(r.output.item).key))
        .map(|(i, _)| i as u32)
        .collect())
}

/// 只在手动指定时才做的配方。熔星炉部件的配料是铁板、玻璃、石头这些常用料，参与自动选择
/// 会在别的配方配料到齐之前把料吃掉。
pub(super) fn manual_ids(recipes: &mw_items::RecipeRegistry) -> BTreeSet<u32> {
    let forge: BTreeSet<String> = mw_content::endgame_forge_recipes::forge_recipes()
        .iter()
        .filter_map(|r| r["id"].as_str().map(str::to_owned))
        .collect();
    recipes
        .all()
        .iter()
        .enumerate()
        .filter(|(_, r)| forge.contains(&r.id))
        .map(|(i, _)| i as u32)
        .collect()
}
