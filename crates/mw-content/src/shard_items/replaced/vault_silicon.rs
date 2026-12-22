//! 库网硅片的来源（待平衡）：装了工业内容时改在压印机里由硅晶锭压出，库网因此从信息时代起。
//!
//! 只装库网、没有工业内容时拿不到硅晶锭，仍用库网自带的烧沙配方。

use mw_items::{Catalog, DataError};
use serde_json::json;

use super::super::balance::PROVISIONAL_PREFIX;

/// 库网自带的烧沙配方，被这里顶替。
const SMELTED: &str = "vault_smelt_silicon";
/// 压片用的工位。不用车床：那里的硅晶锭默认切成光伏切片。
const STAMPER: &str = "vault_stamper";
/// 每根硅晶锭压出的片数。
const SLICES: u32 = 8;
/// 压一根的工时（毫秒）与能耗。
const TIME_MS: u64 = 4000;
const ENERGY: u64 = 120;

/// 把硅片的来源换成硅晶锭。缺硅晶锭或没装库网时什么也不做。
pub(super) fn press_from_boules(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    if ![STAMPER, "boule_silicon", "vault_silicon"]
        .iter()
        .all(|k| exists(k))
    {
        return Ok(());
    }
    if !catalog.drop_recipe(SMELTED) {
        return Ok(());
    }
    let pressed = json!({"id": format!("{PROVISIONAL_PREFIX}vault_silicon"), "station": STAMPER,
        "output": {"item": "vault_silicon", "count": SLICES},
        "inputs": [{"item": "boule_silicon", "count": 1}],
        "time_ms": TIME_MS, "energy": ENERGY});
    catalog.append(
        r#"{"items":[]}"#,
        &json!({"recipes": [pressed]}).to_string(),
    )
}
