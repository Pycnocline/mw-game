//! 生存模式里拿得到什么：从世界里的原料出发，把配方推到不动点。给各包的可达性测试用。

use std::collections::BTreeSet;

use mw_items::{ItemRegistry, RecipeRegistry};

/// 世界里直接挖得到、砍得到的原料；另有 `stellar_particle`，由微粒收集器产出、不走配方表。
pub const RAW: &str = "log cobble sand coal stone glass copper_ore iron_ore tin_ore zinc_ore \
                       nickel_ore quartz ore_sulfur ore_tungsten clay grass \
                       vault_ore_resonite vault_ore_resonite_charged \
                       flower_red flower_blue bloom_gold bloom_white stellar_particle";

/// 从 [`RAW`] 和水出发，连同流体配方能拿到的全部物品键。
/// `allowed` 限定能用的工位（手工和工作台总是准许）。
///
/// `items` 里缺某样原料时报错。
pub fn reachable(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    allowed: impl Fn(&str) -> bool,
) -> Result<BTreeSet<String>, String> {
    let book = crate::station_book().map_err(|e| e.to_string())?;
    let mut have = BTreeSet::new();
    for k in RAW.split_whitespace() {
        have.insert(items.id(k).ok_or_else(|| format!("没有原料 {k}"))?);
    }
    let mut fluids: BTreeSet<&str> = BTreeSet::from(["water"]);
    loop {
        let before = (have.len(), fluids.len());
        for r in book.fluids() {
            let has = |k: &str| items.id(k).is_some_and(|i| have.contains(&i));
            if allowed(&r.station)
                && has(&r.station)
                && r.items_in.iter().all(|(k, _)| has(k))
                && r.fluids_in.iter().all(|(f, _)| fluids.contains(f.as_str()))
            {
                fluids.extend(r.fluids_out.iter().map(|(f, _)| f.as_str()));
                have.extend(r.items_out.iter().filter_map(|(k, _)| items.id(k)));
            }
        }
        for r in recipes.all() {
            let station_ok = matches!(r.station.as_str(), "hand" | "workbench")
                || (allowed(&r.station) && items.id(&r.station).is_some_and(|s| have.contains(&s)));
            if station_ok && r.ingredients().iter().all(|s| have.contains(&s.item)) {
                have.insert(r.output.item);
            }
        }
        if (have.len(), fluids.len()) == before {
            break;
        }
    }
    Ok(have.into_iter().map(|i| items.get(i).key.clone()).collect())
}
