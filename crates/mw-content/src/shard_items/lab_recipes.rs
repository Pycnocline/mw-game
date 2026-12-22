//! 基因实验室耗材的暂定配方（待平衡）：菌种、蜂蜜、生物质与耐温驯化剂，都是徒手配方。
//!
//! 分片只登记了这些物品，没有给来处；缺了它们实验室在生存里无法开工。

use serde_json::Value;

use super::balance::PROVISIONAL_PREFIX;
use super::hand_recipes;
use super::HAND_STATION;

/// 产出、件数、材料。
type Row = (&'static str, u64, &'static [(&'static str, u64)]);

const ROWS: [Row; 6] = [
    ("honey", 2, &[("comb_field", 1)]),
    ("strain_yeast", 1, &[("fruit_puree", 2), ("sawdust", 1)]),
    ("strain_enzyme", 1, &[("honey", 2), ("bone_meal", 1)]),
    ("strain_culture", 1, &[("bone_meal", 2), ("sawdust", 2)]),
    ("biomass", 2, &[("sawdust", 2), ("bone_meal", 1)]),
    ("acclimation_temp", 4, &[("honey", 2), ("sawdust", 2)]),
];

/// 材料或产出未登记的配方整条跳过。
pub(super) fn lab_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(out, _, inputs)| exists(out) && inputs.iter().all(|(k, _)| exists(k)))
        .map(|(out, n, inputs)| {
            let inputs: Vec<(String, u64)> =
                inputs.iter().map(|(k, n)| ((*k).to_owned(), *n)).collect();
            let id = format!("{PROVISIONAL_PREFIX}lab_{out}");
            let out = ((*out).to_owned(), *n);
            hand_recipes::row(&id, HAND_STATION, &inputs, &out, 0, 0)
        })
        .collect()
}
