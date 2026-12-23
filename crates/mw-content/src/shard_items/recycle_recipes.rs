//! 回收机的暂定机器配方（待平衡、待设计）。
//!
//! 分片 `industry-cls-machine-later` 的规则：每种材料返还「配方份额 − 拆解损耗」，四份为一份粉、
//! 余数为碎粉；损耗单列，数值未声明。这里按四分之一份单位给出暂定拆解表：
//! 板 4 份、损耗 1，得 3 份碎粉；齿轮 12 份、损耗 2，得 2 份粉与 2 份碎粉；杆 2 份、无损耗，得 2 份碎粉。
//! 拆解的是金属与合金的成品件，粉、碎粉与成品件的材料必须都已登记。
//! 物品配方只有一个产出，齿轮的碎粉由 [`recycle_byproducts`] 作为第二产出并入机器配方。
//! 编号带 `shardm_recycle_` 前缀。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 回收机工位名：同系列各档共用一份配方，取最低一档的物品键。
pub const RECYCLER_STATION: &str = "recycler_t2";

/// 可拆解的材料。
const MATERIALS: &[&str] = &[
    "iron",
    "copper",
    "tin",
    "lead",
    "zinc",
    "nickel",
    "chromium",
    "gold",
    "silver",
    "aluminum",
    "titanium",
    "tungsten",
    "platinum",
    "uranium",
    "bronze",
    "brass",
    "electrum",
    "nichrome",
    "solder",
    "steel",
    "stainless",
];

/// 成品件形态：物品键前缀、主产出前缀与件数、副产出（碎粉）件数、工时（毫秒）。
struct Form {
    part: &'static str,
    main: &'static str,
    main_n: u32,
    fines_n: u32,
    time_ms: u64,
}

const FORMS: &[Form] = &[
    Form {
        part: "plate",
        main: "fines",
        main_n: 3,
        fines_n: 0,
        time_ms: 2000,
    },
    Form {
        part: "gear",
        main: "powder",
        main_n: 2,
        fines_n: 2,
        time_ms: 3000,
    },
    Form {
        part: "rod",
        main: "fines",
        main_n: 2,
        fines_n: 0,
        time_ms: 1500,
    },
];

/// 没有板、齿轮、杆形态的材料，备用的碎粉路线：`(输入, 材料, 碎粉件数)`。
/// 4 份碎粉合 1 份粉，件数不超过原料直接磨粉所得，绕一圈不会变多。
const SCRAPS: &[(&str, &str, u32)] = &[
    ("coal", "coal", 4),
    ("ore_sulfur", "sulfur", 4),
    ("stone", "stone", 3),
    ("brick", "clay", 3),
    ("tube_plastic", "plastic", 6),
    ("tube_rubber", "rubber", 6),
    ("tube_resin", "resin", 3),
];

fn recipe_id(form: &Form, material: &str) -> String {
    format!("{PROVISIONAL_PREFIX}recycle_{}_{material}", form.part)
}

fn usable(form: &Form, m: &str, exists: &impl Fn(&str) -> bool) -> bool {
    exists(&format!("{}_{m}", form.part))
        && exists(&format!("{}_{m}", form.main))
        && (form.fines_n == 0 || exists(&format!("fines_{m}")))
}

/// 可接入的回收配方。`exists` 判断物品键是否已登记，缺料的配方跳过。
pub fn recycle_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let Some(b) = station_balance(RECYCLER_STATION) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for form in FORMS {
        for m in MATERIALS.iter().filter(|m| usable(form, m, exists)) {
            out.push(
                json!({"id": recipe_id(form, m), "station": RECYCLER_STATION,
                "output": {"item": format!("{}_{m}", form.main), "count": form.main_n},
                "inputs": [{"item": format!("{}_{m}", form.part), "count": 1}],
                "time_ms": form.time_ms, "energy": energy_for(b, form.time_ms)}),
            );
        }
    }
    for &(input, m, n) in SCRAPS {
        let fines = format!("fines_{m}");
        if exists(input) && exists(&fines) {
            let time_ms = 2000;
            out.push(
                json!({"id": format!("{PROVISIONAL_PREFIX}recycle_scrap_{m}"),
                "station": RECYCLER_STATION,
                "output": {"item": fines, "count": n},
                "inputs": [{"item": input, "count": 1}],
                "time_ms": time_ms, "energy": energy_for(b, time_ms)}),
            );
        }
    }
    out
}

/// 回收配方的第二产出：`(配方编号, 物品键, 数量)`。与 [`recycle_recipes`] 同源。
pub fn recycle_byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    let mut out = Vec::new();
    for form in FORMS.iter().filter(|f| f.fines_n > 0) {
        for m in MATERIALS.iter().filter(|m| usable(form, m, exists)) {
            out.push((recipe_id(form, m), format!("fines_{m}"), form.fines_n));
        }
    }
    out
}
