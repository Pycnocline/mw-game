//! 分片装配：把工业类内容分片里的物品与配方追加到物品表尾部，不改变已有编号。
//!
//! 只接入 `kind = "item"` 条目；`material` 不是可持有物，方块与机器本体需要贴图和编号策略，均不在此装配。
//! 配方只在输入输出都已登记时接入，其余跳过并计入报告。机器配方的能耗与工时取自 [`balance`] 的暂定平衡表，编号带 `shardm_` 前缀。

use std::collections::BTreeSet;

use crate::logistics_blocks::logistics_blocks;
use crate::shard::{load_shard, ShardEntry};
use crate::shard_alias::{canonical_key, is_alias, SHARD_ALIASES};
use crate::shard_blocks::shell_blocks;
use crate::shard_names::zh_name;
use mw_items::{Catalog, DataError, ItemRegistry};
use serde_json::{json, Value};

mod alloy_recipes;
mod alum_recipes;
mod balance;
mod battery_recipes;
mod building_recipes;
mod car_recipes;
mod cell_recipes;
mod cement_recipes;
mod charge_recipes;
mod chip_board_recipes;
mod comb_recipes;
mod component_recipes;
mod controller_recipes;
mod convert;
mod cooler;
mod drawer_recipes;
mod extra_items;
mod farm_recipes;
mod fuel_recipes;
mod groups;
mod hand_recipes;
mod lab_recipes;
mod mix_recipes;
mod ore_recipes;
mod pack_owned;
mod recycle_recipes;
mod refinery_recipes;
mod replaced;
mod report;
mod shell_era;
mod shell_recipes;
mod solar_recipes;
mod source_recipes;
mod station_recipes;
mod tool_recipes;
pub use alloy_recipes::{alloy_recipes, ALLOYER_STATION};
pub use balance::{
    assembled_cost, cooler as cooler_balance, energy_for, energy_for_time,
    press_line as press_line_balance, smelter as smelter_balance, station_balance,
    warm_return as warm_return_balance, AssembledCost, StationBalance, PROVISIONAL_PREFIX,
    STATION_BALANCE, STEP_MS, UPGRADE_PARTS,
};
pub use battery_recipes::battery_recipes;
pub use charge_recipes::charge_recipes;
pub use comb_recipes::{comb_byproducts, comb_recipes, COMB_STATION};
pub use component_recipes::{component_recipes, culture_supply_recipes, line_station};
pub use cooler::{
    cooler_timing, hot_item_rows, CoolerTiming, HOT_INGOTS, LINERS, SMELT_BRICK, SMELT_ORES,
    SMELT_SLAG, SMELT_SOOT,
};
pub use farm_recipes::{farm_byproducts, farm_recipes, SAWMILL_PLANKS};
pub use fuel_recipes::fuel_recipes;
pub use groups::{ShardGroup, ENDGAME_GROUPS, INDUSTRY_GROUPS, MAGIC_GROUPS, WORLDEXT_GROUPS};
pub use mix_recipes::{mix_byproducts, mix_recipes, CENTRIFUGE_STATION, MIXER_STATION};
pub use ore_recipes::{ore_byproducts, ore_recipes};
pub use pack_owned::{is_pack_owned, PACK_OWNED}; // 玩法包已有同名物品（含战斗包的骨头）时分片不再追加
pub use recycle_recipes::{recycle_byproducts, recycle_recipes, RECYCLER_STATION};
pub use report::ShardReport;
pub use shell_era::NOT_CRAFTED;
pub use shell_recipes::{mapped_shell_keys, shell_recipes, shell_tier, ShellRecipeCount};
pub use solar_recipes::solar_recipes;
pub use source_recipes::source_recipes;
pub use tool_recipes::tool_recipes;

/// 没有分片给出堆叠上限时的默认值，与现有物品表一致。
pub const DEFAULT_STACK: u32 = 64;

/// 带着自己状态的手持物品（谐导棒）一格一件。
fn stack_of(key: &str) -> u32 {
    match key {
        "wand_t1" | "wand_t2" | "wand_t3" => 1,
        _ => DEFAULT_STACK,
    }
}
/// 没有贴图时界面色块使用的中性灰。
pub const DEFAULT_COLOR: u32 = 0x8C_8C_8C;
/// 无机器的配方使用的工位名；有机器的配方因缺能耗暂不接入。
pub const HAND_STATION: &str = "hand";

/// 把 `base:foo` 形式的分片标识转成物品表键 `foo`。
pub fn item_key(id: &str) -> &str {
    id.split_once(':').map_or(id, |(_, key)| key)
}

/// 读取 `groups` 中的分片，把 `item` 条目追加为物品行，把能解析的配方追加为配方行。
///
/// `known` 是追加前已登记的物品表，用来判断配方引用是否可解析。条目接在 `catalog` 尾部，
/// 顺序为分组顺序、组内条目顺序，已有编号不变。物品键与已有物品重复时返回错误。
pub fn append_shard_items(
    catalog: &mut Catalog,
    known: &ItemRegistry,
    groups: &[ShardGroup],
) -> Result<ShardReport, DataError> {
    let mut report = ShardReport::default();
    let mut rows: Vec<(String, &ShardEntry)> = Vec::new();
    let mut loaded = Vec::new();
    for g in groups {
        loaded.push(load_shard(g.json).map_err(|e| DataError(format!("{}: {e}", g.name)))?);
    }
    for shard in &loaded {
        for e in &shard.entries {
            match e.kind.as_str() {
                "item" if is_alias(item_key(&e.id)) => {
                    // 物品本身改作别名，但条目带的配方照常接入。
                    report.aliased += 1;
                    rows.push((item_key(&e.id).to_owned(), e));
                }
                "item" => rows.push((item_key(&e.id).to_owned(), e)),
                "material" => report.materials_skipped += 1,
                "block" => report.blocks_skipped += 1,
                _ => {}
            }
        }
    }
    let new_keys: BTreeSet<&str> = rows.iter().map(|(k, _)| k.as_str()).collect();
    let is_known = |key: &str| {
        let key = canonical_key(key);
        !is_pack_owned(key) && (known.id(key).is_some() || new_keys.contains(key))
    };
    for (alias, target) in SHARD_ALIASES {
        catalog.alias(alias, target);
    }

    let items: Vec<Value> = rows
        .iter()
        .filter(|(key, _)| !is_alias(key) && known.id(key).is_none() && !is_pack_owned(key))
        .map(|(key, e)| {
            // 名称表优先：分片自带的 name 多为组名，不是单件物品名。
            let name = zh_name(key)
                .or_else(|| e.fields.get("name").and_then(Value::as_str))
                .unwrap_or(key);
            json!({"key": key, "name": name, "category": "material",
                   "max_stack": stack_of(key), "color": DEFAULT_COLOR})
        })
        .collect();
    report.items_added = items.len();
    // 机器壳方块的放置物品，接在分片物品之后；物品表里已有同名物品则不重复追加。
    let mut items = items;
    let mut shell_keys = BTreeSet::new();
    let mut new_shells = Vec::new();
    for shell in shell_blocks()? {
        if is_known(&shell.key) || !shell_keys.insert(shell.key.clone()) {
            continue;
        }
        items.push(
            json!({"key": shell.key, "name": zh_name(&shell.key).unwrap_or(&shell.key), "category": "device",
                          "max_stack": DEFAULT_STACK, "color": DEFAULT_COLOR}),
        );
        new_shells.push(shell.key.clone());
        report.shell_items_added += 1;
    }

    // 物流方块（高档箱罐、各式物品管）的放置物品，同样不重复追加。
    for b in logistics_blocks() {
        if is_known(&b.key) || !shell_keys.insert(b.key.clone()) {
            continue;
        }
        let name = zh_name(&b.key).unwrap_or(&b.key);
        items.push(json!({"key": b.key, "name": name, "category": "device",
                          "max_stack": DEFAULT_STACK, "color": DEFAULT_COLOR}));
        report.logistics_items_added += 1;
    }

    // 热锭物品（冷却器的输入）与混合粉物品（混合机的产出），同样不重复追加。
    extra_items::push_extra_items(&mut items, &mut shell_keys, &is_known, &mut report);

    let mut seen = BTreeSet::new();
    let mut recipes = Vec::new();
    for (_, e) in &rows {
        let Some(list) = e.fields.get("recipes").and_then(Value::as_array) else {
            continue;
        };
        for r in list {
            let (station, inputs, out, time, energy, prov) = match convert::convert(r, &is_known) {
                Ok(v) => v,
                Err(why) => {
                    *report.recipes_skipped.entry(why).or_default() += 1;
                    continue;
                }
            };
            let sig = (station.clone(), inputs.clone(), out.clone(), time, energy);
            if !seen.insert(sig) {
                *report.recipes_skipped.entry("重复配方").or_default() += 1;
                continue;
            }
            let prefix = if prov { PROVISIONAL_PREFIX } else { "shard_" };
            let id = format!("{prefix}{}_{}", out.0, recipes.len());
            recipes.push(hand_recipes::row(
                &id, &station, &inputs, &out, time, energy,
            ));
        }
    }
    // 机器壳放置物品的暂定配方，接在机器配方之后；引用物品以追加后的整张表为准。
    let all_known = |key: &str| is_known(key) || shell_keys.contains(key);
    let (shell, count) = shell_recipes(&new_shells, &all_known);
    report.recipes_added = recipes.len();
    report.ore_recipes = append(&mut recipes, ore_recipes(&all_known));
    recipes.extend([source_recipes(&all_known), fuel_recipes(&all_known)].concat());
    recipes.extend([solar_recipes(&all_known), battery_recipes(&all_known)].concat());
    report.alloy_recipes = append(&mut recipes, alloy_recipes(&all_known));
    report.recycle_recipes = append(&mut recipes, recycle_recipes(&all_known));
    report.mix_recipes = append(&mut recipes, mix_recipes(&all_known));
    report.comb_recipes = append(&mut recipes, comb_recipes(&all_known));
    report.farm_recipes = append(&mut recipes, farm_recipes(&all_known));
    report.charge_recipes = append(&mut recipes, charge_recipes(&all_known));
    report.tool_recipes = append(&mut recipes, tool_recipes(&all_known));
    recipes.extend(chip_board_recipes::chip_board_recipes(&all_known));
    report.component_recipes = append(&mut recipes, component_recipes(&all_known));
    report.culture_recipes = append(&mut recipes, culture_supply_recipes(&all_known));
    recipes.extend(drawer_recipes::drawer_recipes(&all_known));
    recipes.extend(lab_recipes::lab_recipes(&all_known));
    recipes.extend(controller_recipes::controller_recipes(&all_known));
    recipes.extend(building_recipes::building_recipes(&all_known));
    recipes.extend(refinery_recipes::refinery_recipes(&all_known));
    recipes.extend(cell_recipes::cell_recipes(&all_known));
    recipes.extend(station_recipes::station_recipes(&all_known));
    recipes.extend(car_recipes::car_recipes(&all_known));
    recipes.extend(alum_recipes::alum_recipes(&all_known));
    recipes.extend(cement_recipes::cement_recipes(&all_known));
    recipes.extend(shell);
    report.shell_recipes = count;
    catalog.append(
        &json!({ "items": items }).to_string(),
        &json!({ "recipes": recipes }).to_string(),
    )?;
    replaced::apply(catalog, &all_known).map(|()| report)
}

/// 把一组配方接在后面，返回这组有几条。
fn append(all: &mut Vec<Value>, more: Vec<Value>) -> usize {
    let n = more.len();
    all.extend(more);
    n
}
