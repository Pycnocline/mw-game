//! 机器壳的行为映射：读入 `data/shell_machines.json`，方块表里没有的壳跳过。

use crate::content::{Content, ContentError};
use crate::content_cooler::COOLER_STATION;
use crate::data::Tier1;
use crate::shard_items::{
    comb_byproducts, farm_byproducts, mix_byproducts, ore_byproducts, recycle_byproducts,
};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_world::BlockRegistry;

/// 机器壳的化工行为映射。
pub const SHELL_CHEM_JSON: &str = include_str!("../data/shell_chem.json");

/// 机器壳的行为映射：高档加工机、储能与光伏，以及 0 至 7 档电缆。数值为暂定值。
pub const SHELL_JSON: &str = include_str!("../data/shell_machines.json");

/// 行为映射里有自己窗口的方块名：加工机、储能与发电机，不含电缆。
pub fn shell_window_blocks() -> Result<Vec<String>, ContentError> {
    let d: Tier1 = serde_json::from_str(SHELL_JSON).map_err(|e| ContentError(e.to_string()))?;
    let machines = d.machines.into_iter().map(|m| m.block);
    let storages = d.storages.into_iter().map(|s| s.block);
    let generators = d.generators.into_iter().map(|g| g.block);
    Ok(machines.chain(storages).chain(generators).collect())
}

impl Content {
    /// 机器壳的行为映射。方块表里没有的方块（例如只装了旧方块的宿主）跳过，
    /// 跳过的方块名可由 [`Self::skipped_blocks`] 查到。与 [`Self::load`] 并用。
    pub fn load_shell(
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        let mut d: Tier1 =
            serde_json::from_str(SHELL_JSON).map_err(|e| ContentError(e.to_string()))?;
        let mut skipped = Vec::new();
        let mut keep = |name: &str| {
            let known = blocks.lookup(name).is_some();
            if !known {
                skipped.push(name.to_owned());
            }
            known
        };
        d.cables.retain(|c| keep(&c.block));
        d.generators.retain(|c| keep(&c.block));
        d.storages.retain(|c| keep(&c.block));
        d.machines.retain(|c| keep(&c.block));
        let coolers: Vec<_> = d
            .machines
            .iter()
            .filter(|m| m.station == COOLER_STATION)
            .filter_map(|m| Some((blocks.lookup(&m.block)?, m.tier)))
            .collect();
        let mut out = Self::from_def(
            d,
            items,
            recipes,
            blocks,
            crate::content::SHELL_MACHINE_FLUID_RECIPE_BASE,
        )?;
        out.add_coolers(items, &coolers)?;
        out.skipped = skipped;
        out.add_byproducts(items, recipes, &ore_byproducts())?;
        out.add_byproducts(
            items,
            recipes,
            &recycle_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        out.add_byproducts(
            items,
            recipes,
            &mix_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        out.add_byproducts(
            items,
            recipes,
            &comb_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        out.add_byproducts(
            items,
            recipes,
            &farm_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        Ok(out)
    }

    /// 机器壳的化工行为映射：化工控制器的裂解与分馏塔控制器按层数收集。
    /// 流体表与一档化工内容相同，编号接在其后；与 [`Self::load_shell`] 并用。
    pub fn load_shell_chem(
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        let mut d: Tier1 =
            serde_json::from_str(SHELL_CHEM_JSON).map_err(|e| ContentError(e.to_string()))?;
        let mut skipped = Vec::new();
        d.machines.retain(|m| {
            let known = blocks.lookup(&m.block).is_some();
            if !known {
                skipped.push(m.block.clone());
            }
            known
        });
        let mut out = Self::from_def(
            d,
            items,
            recipes,
            blocks,
            crate::content::SHELL_FLUID_RECIPE_BASE,
        )?;
        out.skipped = skipped;
        Ok(out)
    }

    /// Adds a second output to machine recipes: `(recipe id, item key, count)`.
    /// Item recipes have one output, so by-products such as tailings and slag are
    /// attached here. Recipes missing from the registry are skipped.
    fn add_byproducts(
        &mut self,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        extra: &[(String, String, u32)],
    ) -> Result<(), ContentError> {
        for (rid, key, n) in extra {
            let Some(index) = recipes.all().iter().position(|r| &r.id == rid) else {
                continue;
            };
            let item = items
                .id(key)
                .ok_or_else(|| ContentError(format!("unknown item {key}")))?
                .0;
            for list in self.recipes.values_mut() {
                for r in list.iter_mut().filter(|r| r.id == index as u32) {
                    r.outputs.push((item, *n));
                }
            }
        }
        Ok(())
    }

    /// [`Self::load_shell`] 因方块表缺少而跳过的方块名。
    pub fn skipped_blocks(&self) -> &[String] {
        &self.skipped
    }
}
