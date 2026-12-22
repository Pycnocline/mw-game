//! 蜂框、蜂场模块与诱变剂的暂定合成配方（待平衡）。
//! 蜂框是四块木板加蜂蜡和一件特征材料；模块是四个铁锭加一件特征材料。

use serde_json::{json, Value};

use super::PROVISIONAL_PREFIX;

/// 产物与它在底料之外的特征材料。
const FRAMES: [(&str, &str); 6] = [
    ("hive_frame_life", "beeswax"),
    ("hive_frame_yield", "copper_ingot"),
    ("hive_frame_mutate", "mutagen"),
    ("hive_frame_stable", "iron_ingot"),
    ("hive_frame_humid", "sand"),
    ("hive_frame_climate", "coal"),
];
const MODULES: [(&str, &str); 4] = [
    ("apiary_module_mutate", "mutagen"),
    ("apiary_module_stable", "beeswax"),
    ("apiary_module_pollinate", "pollen_cluster"),
    ("apiary_module_sieve", "copper_ingot"),
];

fn row(out: &str, inputs: Vec<&str>) -> Value {
    json!({"id": format!("{PROVISIONAL_PREFIX}{out}"), "station": "workbench",
        "shapeless": inputs, "output": {"item": out, "count": 1}})
}

/// 产物或任一原料未登记的配方整条跳过。
pub(super) fn apiary_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let frames = FRAMES.iter().map(|(out, mark)| {
        (
            *out,
            vec!["plank", "plank", "plank", "plank", "beeswax", *mark],
        )
    });
    let modules = MODULES.iter().map(|(out, mark)| {
        let base = ["iron_ingot"; 4];
        (*out, base.into_iter().chain([*mark]).collect())
    });
    let mutagen = (
        "mutagen",
        vec!["pollen_cluster", "pollen_cluster", "beeswax"],
    );
    frames
        .chain(modules)
        .chain([mutagen])
        .filter(|(out, inputs)| exists(out) && inputs.iter().all(|k| exists(k)))
        .map(|(out, inputs)| row(out, inputs))
        .collect()
}
