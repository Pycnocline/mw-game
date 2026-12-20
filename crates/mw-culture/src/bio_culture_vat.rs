//! 发酵缸、培养箱与培养罐的内容规则：菌种表装载、培养箱批次、浸出渣成分。
//!
//! 培养、吻合度与产量结算复用 [`crate::Vat`]；本模块只提供常量、数据装载和培养箱计时。
//! 时间一律为游戏毫秒，整数运算。

use crate::VatRules;
use serde_json::{json, Value};

/// 培养罐每组所需的菌群量。
pub const GROUP_COLONY: u32 = 40;
/// 一级罐体的菌群上限。
pub const COLONY_CAP: u32 = 160;
/// 培养罐基础功率，每秒瓦数。
pub const BASE_POWER_W: u32 = 16;
/// 目标温度每偏离区域气候一档增加的功率，每秒瓦数。
pub const SHIFT_POWER_W: u32 = 8;
/// 发酵缸相对培养罐的时长倍数。
pub const HAND_TIME_X: u64 = 4;
/// 培养箱做出一管菌种的时间，10 分钟。
pub const INCUBATE_MS: u64 = 600_000;
/// 培养箱每管菌种消耗的果泥，以 1/4 份计，即 1 份。
pub const INCUBATE_PUREE_QUARTERS: u32 = 4;
/// 培养箱每管菌种消耗的蜂蜜，以 1/4 份计，即 1/4 份。
pub const INCUBATE_HONEY_QUARTERS: u32 = 1;
/// 1 份浸出渣含伴生矿物的微份数。
pub const RESIDUE_ACCOMPANY_MICRO: u32 = 60;
/// 1 份浸出渣含痕量矿物的微份数。
pub const RESIDUE_TRACE_MICRO: u32 = 60;
/// 培养罐机器标识。
pub const VAT_MACHINE: &str = "base:culture_vat_t3";

/// 培养箱可选的四种菌种标识。
pub const STRAINS: [&str; 4] = [
    "base:strain_yeast",
    "base:strain_enzyme",
    "base:strain_culture",
    "base:strain_leach",
];

/// 培养箱做出若干管菌种的原料，单位为 1/4 份。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Incubation {
    /// 果泥，1/4 份。
    pub puree_quarters: u32,
    /// 蜂蜜，1/4 份。
    pub honey_quarters: u32,
}

/// 连续做 `tubes` 管菌种所需的原料。
pub fn incubation_cost(tubes: u32) -> Incubation {
    Incubation {
        puree_quarters: INCUBATE_PUREE_QUARTERS.saturating_mul(tubes),
        honey_quarters: INCUBATE_HONEY_QUARTERS.saturating_mul(tubes),
    }
}

/// 自 `start_ms` 连续运行到 `now_ms`，培养箱已完成的菌种管数；与推进步长无关。
pub fn tubes_done(start_ms: u64, now_ms: u64) -> u64 {
    now_ms.saturating_sub(start_ms) / INCUBATE_MS
}

/// 培养箱能选择的菌种；不在四种之内返回假。
pub fn is_strain(id: &str) -> bool {
    STRAINS.contains(&id)
}

/// `units` 份浸出渣含有的（伴生，痕量）微份数。
pub fn residue_micro(units: u32) -> (u64, u64) {
    (
        u64::from(units) * u64::from(RESIDUE_ACCOMPANY_MICRO),
        u64::from(units) * u64::from(RESIDUE_TRACE_MICRO),
    )
}

/// 由分片条目装载培养罐规则。菌种条目取 `fields.optimal_temp` 与机器为培养罐的配方
/// （`inputs`、`outputs_milli`、`ms`、可选 `partial`）；控制器条目提供 `group_colony` 等参数。
pub fn vat_rules_from_entries(entries: &[Value]) -> Result<VatRules, String> {
    let find = |id: &str| entries.iter().find(|e| e["id"] == id);
    let ctl = find(VAT_MACHINE).ok_or("missing vat controller")?;
    let hand = find("base:ferment_vat").ok_or("missing ferment vat")?;
    let mut strains = Vec::new();
    for id in STRAINS {
        let e = find(id).ok_or_else(|| format!("missing strain {id}"))?;
        let r = e["fields"]["recipes"]
            .as_array()
            .and_then(|a| a.iter().find(|r| r["machine"] == VAT_MACHINE))
            .ok_or_else(|| format!("strain {id} has no vat recipe"))?;
        strains.push(json!({
            "id": id, "optimal_temp": e["fields"]["optimal_temp"],
            "recipe": {"inputs": r["inputs"], "outputs": r["outputs_milli"],
                       "partial": r["partial"], "duration_ms": r["ms"]},
        }));
    }
    let c = &ctl["fields"];
    let json = json!({
        "strains": strains, "group_colony": c["group_colony"], "colony_cap": c["colony_cap"],
        "base_power_w": c["base_power_w"], "shift_power_w": c["shift_power_w"],
        "hand_time_x": hand["fields"]["hand_time_x"],
    });
    VatRules::from_json(&json.to_string())
}
