//! 终局分档提量（暂定）：只有三件终局建筑的核心涨到亿级以上，前中期配方不动。
//!
//! 单件总原料按矿石计：储能塔核心约 1.15 亿，七级解析炉控制器约 11.5 亿，熔星炉控制器约 115 亿。
//! 主料只用钻机能直接采到的五种金属致密核，经核架、核块、核阵三层压缩，配料数都不超过 64。
//! 锌和镍在矿根里只占一成，用量取其余金属的一半：同档三台钻机（铁、铜、锡矿根）约 32 小时备齐。

use serde_json::{json, Value};

/// 本模块登记的中间件物品键与名字。
const PARTS: [(&str, &str); 3] = [
    ("dense_frame", "致密核架"),
    ("dense_block", "致密核块"),
    ("dense_matrix", "致密核阵"),
];

/// 核架里每种致密核的数量。
const CORES: [(&str, u64); 5] = [
    ("dense_core_iron", 16),
    ("dense_core_copper", 16),
    ("dense_core_tin", 16),
    ("dense_core_zinc", 8),
    ("dense_core_nickel", 8),
];

/// `(产出, 配料, 件数)`：高一层吃低一层。
const STEPS: [(&str, &str, u64); 5] = [
    ("dense_block", "dense_frame", 12),
    ("dense_matrix", "dense_block", 12),
    ("vault_core", "dense_matrix", 1),
    ("resolver_controller_t7", "dense_matrix", 10),
    ("star_forge_core_controller", "resolver_controller_t7", 10),
];

/// 中间件的物品行。
pub(crate) fn item_rows() -> Vec<Value> {
    PARTS
        .iter()
        .map(|(key, name)| {
            json!({"key": key, "name": name, "category": "material", "max_stack": 64,
                   "color": 9_211_020})
        })
        .collect()
}

/// `(产出, 配料表)`。
pub(crate) fn recipes() -> Vec<(&'static str, Vec<(&'static str, u64)>)> {
    let mut out = vec![("dense_frame", CORES.to_vec())];
    out.extend(STEPS.map(|(made, part, n)| (made, vec![(part, n)])));
    out
}
