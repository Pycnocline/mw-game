//! 冶炼线的暂定机器配方（待平衡、待设计）：洗选机、尾砂分离机与二、三档熔炉。
//!
//! 分片 `industry-ore` 只写了类别：洗选机“破碎矿石出粉与尾砂”，分离机“尾砂补收主产物、
//! 伴生与痕量”，熔炉“矿石直接出锭与炉渣”，数量均为待设计。物品表里没有“破碎矿石”“主产物”
//! 这类通用形态的独立物品，因此这里按已有的铁、铜两条线各落一组暂定配方：
//! 破碎矿石取旧表的粉（压碎机产物），粉取分片物品 `powder_*`，主产物回到旧表的粉。
//! 比例取质量守恒：输入件数等于主产出加副产出件数。伴生与痕量没有对应物品，不产出，待设计。
//!
//! 一条配方可有第二产出（尾砂、炉渣）。物品配方只有一个产出，第二产出由 [`ore_byproducts`]
//! 给出，装配机器时并入机器配方。编号带 `shardm_ore_` 前缀。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 一条暂定冶炼配方：编号尾、工位、输入、主产出、副产出（可无）、工时（毫秒）。
struct OreRecipe {
    tail: &'static str,
    station: &'static str,
    input: (&'static str, u32),
    main: (&'static str, u32),
    side: Option<(&'static str, u32)>,
    time_ms: u64,
}

const RECIPES: &[OreRecipe] = &[
    // 洗选：3 份破碎矿石分出 2 份粉与 1 份尾砂。
    OreRecipe {
        tail: "wash_iron",
        station: "washer_t1",
        input: ("iron_dust", 3),
        main: ("powder_iron", 2),
        side: Some(("tailings", 1)),
        time_ms: 3000,
    },
    OreRecipe {
        tail: "wash_copper",
        station: "washer_t1",
        input: ("copper_dust", 3),
        main: ("powder_copper", 2),
        side: Some(("tailings", 1)),
        time_ms: 3000,
    },
    // 分离：4 份尾砂补收 1 份主产物（旧表的粉）。
    OreRecipe {
        tail: "separate_iron",
        station: "separator_t3",
        input: ("tailings", 4),
        main: ("iron_dust", 1),
        side: None,
        time_ms: 5000,
    },
    // 直接熔炼：3 份矿石出 2 份锭与 1 份炉渣，声明损耗。
    OreRecipe {
        tail: "smelt_iron_ore",
        station: "furnace_t2",
        input: ("iron_ore", 3),
        main: ("iron_ingot", 2),
        side: Some(("slag", 1)),
        time_ms: 4000,
    },
    OreRecipe {
        tail: "smelt_copper_ore",
        station: "furnace_t2",
        input: ("copper_ore", 3),
        main: ("copper_ingot", 2),
        side: Some(("slag", 1)),
        time_ms: 4000,
    },
];

fn recipe_id(r: &OreRecipe) -> String {
    format!("{PROVISIONAL_PREFIX}ore_{}", r.tail)
}

fn usable(r: &OreRecipe, exists: &impl Fn(&str) -> bool) -> bool {
    [Some(r.input.0), Some(r.main.0), r.side.map(|s| s.0)]
        .into_iter()
        .flatten()
        .all(exists)
}

/// 可接入的冶炼配方（物品配方，单一主产出）。`exists` 判断物品键是否已登记，缺料的配方跳过。
pub fn ore_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    RECIPES
        .iter()
        .filter(|r| usable(r, exists))
        .filter_map(|r| {
            let b = station_balance(r.station)?;
            Some(json!({"id": recipe_id(r), "station": r.station,
                "output": {"item": r.main.0, "count": r.main.1},
                "inputs": [{"item": r.input.0, "count": r.input.1}],
                "time_ms": r.time_ms, "energy": energy_for(b, r.time_ms)}))
        })
        .collect()
}

/// 冶炼配方的第二产出：`(配方编号, 物品键, 数量)`。与 [`ore_recipes`] 同源，装配机器时并入机器配方。
pub fn ore_byproducts() -> Vec<(String, String, u32)> {
    RECIPES
        .iter()
        .filter_map(|r| r.side.map(|(k, n)| (recipe_id(r), k.to_owned(), n)))
        .collect()
}
