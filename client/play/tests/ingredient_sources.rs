//! 配方链不断：任何配方要的料和工位，生存里都拿得到。
//!
//! 从挖得到的原料出发推到不动点。世界和站点规则给出、配方表里没有的东西列在 [`GIVEN`]；
//! 目前确实没有来源的列在 [`MISSING`]。新加配方引入的断点会让这里失败；补上来源后把那一行删掉。

use std::collections::BTreeSet;

use mw_content::shard_items::{
    comb_byproducts, farm_byproducts, mix_byproducts, ore_byproducts, recycle_byproducts,
};
use mw_items::{ItemRegistry, ItemStack, Kind, Recipe, RecipeRegistry};

/// 配方表之外的来源：`(物品, 怎么来)`。
const GIVEN: &[(&str, &str)] = &[
    ("ice", "世界里生成"),
    ("pack_ice", "世界里生成"),
    ("blue_ice", "世界里生成"),
    ("wet_sponge", "海绵吸水"),
    ("ingot_steel", "钢铁厂工序"),
    ("bloom_pink", "世界里生成"),
    ("lavender", "世界里生成"),
    ("flower_violet", "世界里生成"),
    ("log_birch", "世界里生成"),
    ("log_pine", "世界里生成"),
    ("log_redwood", "世界里生成"),
    ("log_steam", "世界里生成"),
    ("limestone", "世界里生成"),
    ("cooled_basalt", "世界里生成"),
    ("specialty_red_crystal", "世界里生成"),
    ("specialty_resin_vine", "世界里生成"),
    ("comb_amber", "蜂场与离心"),
    ("comb_bone", "蜂场与离心"),
    ("comb_compost", "蜂场与离心"),
    ("comb_deep", "蜂场与离心"),
    ("comb_dye_blue", "蜂场与离心"),
    ("comb_dye_red", "蜂场与离心"),
    ("comb_dye_yellow", "蜂场与离心"),
    ("comb_ferment", "蜂场与离心"),
    ("comb_field", "蜂场与离心"),
    ("comb_frost", "蜂场与离心"),
    ("comb_fruit", "蜂场与离心"),
    ("comb_marsh", "蜂场与离心"),
    ("comb_milk", "蜂场与离心"),
    ("comb_oil", "蜂场与离心"),
    ("comb_seed", "蜂场与离心"),
    ("comb_silk", "蜂场与离心"),
    ("comb_sugar", "蜂场与离心"),
    ("comb_wax", "蜂场与离心"),
    ("pollen_cluster", "蜂场与离心"),
    ("produce_chili", "种出来"),
    ("produce_cotton", "种出来"),
    ("produce_herb", "种出来"),
    ("produce_wheat", "种出来"),
    ("egg", "养殖与钓鱼"),
    ("fleece", "养殖与钓鱼"),
    ("raw_fish", "养殖与钓鱼"),
    ("raw_meat", "养殖与钓鱼"),
    ("herb_extract", "蒸馏台"),
    ("sulfur", "铜厂工序"),
    ("plate_plastic", "炼化厂工序"),
    ("ic_g2", "封装厂工序"),
    ("ic_g3", "封装厂工序"),
    ("ic_g4", "封装厂工序"),
    ("battery_pack_t2", "电池厂工序"),
    ("cell_t2_empty", "电池放空"),
    ("cell_t3_empty", "电池放空"),
    ("fission_rod_aged", "反应堆"),
    ("fission_rod_cooled", "冷却池"),
    ("stellar_particle", "微粒收集器"),
    ("catalyst_alloy_ingot", "催化熔炉"),
];

/// 还没有来源的料：`(物品, 归谁补)`。
const MISSING: &[(&str, &str)] = &[
    ("actuator_t7", "七档组件要上面几种金属：材料线"),
    ("casing_t7", "七档组件要上面几种金属：材料线"),
    ("control_board_t7", "七档组件要上面几种金属：材料线"),
    ("drive_t7", "七档组件要上面几种金属：材料线"),
    ("fines_chromium", "世界里缺铬、银、铂矿：材料线"),
    ("fines_clay", "备用磨粉路线，不挡别的产物"),
    ("fines_coal", "备用磨粉路线，不挡别的产物"),
    ("fines_electrum", "世界里缺铬、银、铂矿：材料线"),
    ("fines_nichrome", "世界里缺铬、银、铂矿：材料线"),
    ("fines_plastic", "备用磨粉路线，不挡别的产物"),
    ("fines_platinum", "世界里缺铬、银、铂矿：材料线"),
    ("fines_resin", "备用磨粉路线，不挡别的产物"),
    ("fines_rubber", "备用磨粉路线，不挡别的产物"),
    ("fines_silver", "世界里缺铬、银、铂矿：材料线"),
    ("fines_stainless", "世界里缺铬、银、铂矿：材料线"),
    ("fines_stone", "备用磨粉路线，不挡别的产物"),
    ("fines_sulfur", "备用磨粉路线，不挡别的产物"),
    ("gear_chromium", "世界里缺铬、银、铂矿：材料线"),
    ("gear_electrum", "世界里缺铬、银、铂矿：材料线"),
    ("gear_nichrome", "世界里缺铬、银、铂矿：材料线"),
    ("gear_platinum", "世界里缺铬、银、铂矿：材料线"),
    ("gear_silver", "世界里缺铬、银、铂矿：材料线"),
    ("gear_stainless", "世界里缺铬、银、铂矿：材料线"),
    ("ingot_chromium", "世界里缺铬、银、铂矿：材料线"),
    ("ingot_electrum", "世界里缺铬、银、铂矿：材料线"),
    ("ingot_nichrome", "世界里缺铬、银、铂矿：材料线"),
    ("ingot_platinum", "世界里缺铬、银、铂矿：材料线"),
    ("ingot_silver", "世界里缺铬、银、铂矿：材料线"),
    ("ingot_stainless", "世界里缺铬、银、铂矿：材料线"),
    ("plate_chromium", "世界里缺铬、银、铂矿：材料线"),
    ("plate_electrum", "世界里缺铬、银、铂矿：材料线"),
    ("plate_nichrome", "世界里缺铬、银、铂矿：材料线"),
    ("plate_platinum", "世界里缺铬、银、铂矿：材料线"),
    ("plate_resin", "半导体厂用，缺压树脂板一步：厂区线"),
    ("plate_silver", "世界里缺铬、银、铂矿：材料线"),
    ("plate_stainless", "世界里缺铬、银、铂矿：材料线"),
    ("rod_chromium", "世界里缺铬、银、铂矿：材料线"),
    ("rod_electrum", "世界里缺铬、银、铂矿：材料线"),
    ("rod_nichrome", "世界里缺铬、银、铂矿：材料线"),
    ("rod_platinum", "世界里缺铬、银、铂矿：材料线"),
    ("rod_silver", "世界里缺铬、银、铂矿：材料线"),
    ("rod_stainless", "世界里缺铬、银、铂矿：材料线"),
    ("tube_chromium", "世界里缺铬、银、铂矿：材料线"),
    ("tube_electrum", "世界里缺铬、银、铂矿：材料线"),
    ("tube_nichrome", "世界里缺铬、银、铂矿：材料线"),
    ("tube_plastic", "备用磨粉路线，不挡别的产物"),
    ("tube_platinum", "世界里缺铬、银、铂矿：材料线"),
    ("tube_rubber", "备用磨粉路线，不挡别的产物"),
    ("tube_silver", "世界里缺铬、银、铂矿：材料线"),
    ("tube_stainless", "世界里缺铬、银、铂矿：材料线"),
    ("wire_chromium", "世界里缺铬、银、铂矿：材料线"),
    ("wire_electrum", "世界里缺铬、银、铂矿：材料线"),
    ("wire_nichrome", "世界里缺铬、银、铂矿：材料线"),
    ("wire_platinum", "世界里缺铬、银、铂矿：材料线"),
    ("wire_silver", "世界里缺铬、银、铂矿：材料线"),
    ("wire_stainless", "世界里缺铬、银、铂矿：材料线"),
];

fn add(
    recipes: &mut RecipeRegistry,
    id: String,
    station: &str,
    inputs: Vec<ItemStack>,
    out: ItemStack,
) {
    let kind = Kind::Process {
        inputs,
        time_ms: 1,
        energy: 1,
    };
    recipes
        .add(Recipe {
            id,
            station: station.to_owned(),
            kind,
            output: out,
        })
        .unwrap();
}

/// 副产在单产物配方表里看不见，逐条补成同料同工位的配方。
fn add_byproducts(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
    let exists = |k: &str| items.id(k).is_some();
    let all = [
        ore_byproducts(),
        farm_byproducts(&exists),
        mix_byproducts(&exists),
        comb_byproducts(&exists),
        recycle_byproducts(&exists),
    ];
    for (i, (from, key, n)) in all.into_iter().flatten().enumerate() {
        let Some(r) = recipes.get(&from).cloned() else {
            continue;
        };
        let Some(out) = items.id(&key) else { continue };
        let id = format!("side_{i}");
        add(
            recipes,
            id,
            &r.station,
            r.ingredients(),
            ItemStack::new(out, n),
        );
    }
}

fn given(items: &ItemRegistry, recipes: &mut RecipeRegistry) {
    for (i, &(key, _)) in GIVEN.iter().enumerate() {
        let id = items.id(key).unwrap_or_else(|| panic!("没有物品 {key}"));
        let out = ItemStack::new(id, 1);
        add(recipes, format!("given_{i}"), "hand", vec![], out);
    }
}

/// 要用到却拿不到的：没有任何配方产出的料，加上补齐它们以后仍然绕不出来的
/// （只靠互相转化、没有起点，例如熔了铸、铸了熔）。
fn blocking(items: &ItemRegistry, recipes: &mut RecipeRegistry) -> BTreeSet<String> {
    let book = mw_content::station_book().unwrap();
    let mut wanted = BTreeSet::new();
    for r in recipes.all() {
        wanted.extend(
            r.ingredients()
                .iter()
                .map(|s| items.get(s.item).key.clone()),
        );
        wanted.insert(r.station.clone());
    }
    for r in book.fluids() {
        wanted.extend(r.items_in.iter().map(|(k, _)| k.clone()));
        wanted.insert(r.station.clone());
    }
    let fluid_made: BTreeSet<&str> = book
        .fluids()
        .iter()
        .flat_map(|r| r.items_out.iter().map(|(k, _)| k.as_str()))
        .collect();
    let have = mw_content::survival::reachable(items, recipes, |_| true).unwrap();
    let roots: BTreeSet<String> = wanted
        .iter()
        .filter(|k| !have.contains(*k) && !fluid_made.contains(k.as_str()))
        .filter(|k| items.id(k).is_some_and(|i| recipes.makers(i).is_empty()))
        .cloned()
        .collect();
    for (i, key) in roots.iter().enumerate() {
        let out = ItemStack::new(items.id(key).unwrap(), 1);
        add(recipes, format!("root_{i}"), "hand", vec![], out);
    }
    let have = mw_content::survival::reachable(items, recipes, |_| true).unwrap();
    let cycles = wanted
        .into_iter()
        .filter(|k| !have.contains(k) && items.id(k).is_some());
    roots.iter().cloned().chain(cycles).collect()
}

#[test]
fn every_ingredient_has_a_source() {
    let (items, mut recipes) = mw_play::default_items().unwrap();
    add_byproducts(&items, &mut recipes);
    given(&items, &mut recipes);
    let found = blocking(&items, &mut recipes);
    let listed: BTreeSet<String> = MISSING.iter().map(|m| m.0.to_owned()).collect();
    let new: Vec<_> = found.difference(&listed).collect();
    let fixed: Vec<_> = listed.difference(&found).collect();
    assert!(new.is_empty(), "新的断点（没有来源的料）：{new:?}");
    assert!(
        fixed.is_empty(),
        "这些已经有来源，从 MISSING 删掉：{fixed:?}"
    );
}

/// 没有合成配方也说得通的机器：只给创造模式，或配方归别的工作。
const UNCRAFTED_MACHINES: &[(&str, &str)] = &[];

/// 有窗口的机器（不当配料的也算）生存里都造得出来。
#[test]
fn every_machine_can_be_built() {
    let (items, mut recipes) = mw_play::default_items().unwrap();
    add_byproducts(&items, &mut recipes);
    given(&items, &mut recipes);
    blocking(&items, &mut recipes);
    let have = mw_content::survival::reachable(&items, &recipes, |_| true).unwrap();
    let lost: BTreeSet<String> = mw_content::shell_window_blocks()
        .unwrap()
        .iter()
        .map(|b| b.trim_start_matches("base:").to_owned())
        .filter(|k| items.id(k).is_some() && !have.contains(k))
        .collect();
    let listed: BTreeSet<String> = UNCRAFTED_MACHINES.iter().map(|m| m.0.to_owned()).collect();
    let new: Vec<_> = lost.difference(&listed).collect();
    let fixed: Vec<_> = listed.difference(&lost).collect();
    assert!(new.is_empty(), "生存里造不出来的机器：{new:?}");
    assert!(fixed.is_empty(), "这些已经造得出来，从清单删掉：{fixed:?}");
}
