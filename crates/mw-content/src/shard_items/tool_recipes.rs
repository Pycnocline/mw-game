//! 手持工具的暂定配方（待平衡）。分片只登记了工具本身，没有给原料；编号带 `shardm_` 前缀。
//!
//! 区域建造器与手持电池从电气时代起（铝料），二型建造器到信息时代（钛料）。

use serde_json::{json, Map, Value};

use super::balance::PROVISIONAL_PREFIX;

type Row = (
    &'static str,
    [&'static str; 3],
    &'static [(&'static str, &'static str)],
);

/// 手持工具配方。`exists` 判断物品键是否已登记，缺料的跳过。
pub fn tool_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    // (产物, 三行摆法, 各字母对应的原料)
    let rows: [Row; 5] = [
        // 线缆钳：两片铁钳口、一根铁轴、两根木柄。
        (
            "cable_cutter",
            ["I I", " I ", "S S"],
            &[("I", "iron_ingot"), ("S", "stick")],
        ),
        // 遗迹罗盘：铜壳里架一根铁针。找第一座遗迹要用，所以铁器时代就能做。
        (
            "ruin_compass",
            [" C ", "CIC", " C "],
            &[("C", "copper_ingot"), ("I", "iron_ingot")],
        ),
        // 空电池：铝壳、铜极、一块继电器。
        (
            "cell_t1_empty",
            [" C ", "PRP", " P "],
            &[
                ("C", "copper_ingot"),
                ("P", "plate_aluminum"),
                ("R", "circuit"),
            ],
        ),
        (
            "area_builder_l1",
            ["PRP", "GKG", "PRP"],
            &[
                ("P", "plate_aluminum"),
                ("R", "circuit"),
                ("G", "gear_aluminum"),
                ("K", "casing_t4"),
            ],
        ),
        (
            "area_builder_l2",
            ["PRP", "GBG", "PKP"],
            &[
                ("P", "plate_titanium"),
                ("R", "circuit"),
                ("G", "gear_titanium"),
                ("B", "area_builder_l1"),
                ("K", "casing_t5"),
            ],
        ),
    ];
    rows.into_iter()
        .filter(|(out, _, keys)| exists(out) && keys.iter().all(|(_, item)| exists(item)))
        .map(|(out, shape, keys)| {
            let key: Map<String, Value> = keys
                .iter()
                .map(|(letter, item)| ((*letter).to_owned(), json!(item)))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}tool_{out}"), "station": "workbench",
                "shape": shape, "key": key, "output": {"item": out, "count": 1}})
        })
        .collect()
}
