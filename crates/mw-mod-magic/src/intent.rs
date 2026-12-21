//! 玩家意图到系统命令的翻译。
//!
//! 联机客户端只能说“我要做什么”，谐谱之类的数值一律在这里由服务端从权威状态推出；
//! 单机走同一份翻译，两种模式规则一致。意图三段：系统、动作、一个参数：
//! - `base:research_store register 格号`：把发起者背包该格的物品登记为研究样本（暂不消耗物品）；
//! - `base:research_store unlock 研究项`：按需求确认解锁。

use crate::base_spectra::BASE_SPECTRA;
use crate::research::{research_need, RESEARCH_ID};

/// 有手工谐谱的基础材料键（不带 `base:`）。
pub fn base_material_items() -> impl Iterator<Item = &'static str> {
    BASE_SPECTRA.iter().map(|(k, _)| *k)
}

/// 基础材料的谐谱，写成 `谐质 数量 …`；没有登记谐谱的物品为 `None`。
fn spectrum_words(item: &str) -> Option<String> {
    let key = item.strip_prefix("base:").unwrap_or(item);
    let (_, parts) = BASE_SPECTRA.iter().find(|(k, _)| *k == key)?;
    let words: Vec<String> = parts.iter().map(|(e, n)| format!("{e} {n}")).collect();
    Some(words.join(" "))
}

/// 把意图翻译成 `(系统标识, 系统命令)`。`held` 按格号给出发起者背包里的物品键。
/// 失败时返回给玩家看的原因。
pub fn translate_intent(
    system: &str,
    verb: &str,
    arg: &str,
    held: impl Fn(u16) -> Option<String>,
) -> Result<(&'static str, String), String> {
    match (system, verb) {
        (RESEARCH_ID, "register") => {
            let slot = arg.parse().map_err(|_| "格号无效")?;
            let item = held(slot).ok_or("这一格没有物品")?;
            let words = spectrum_words(&item).ok_or("这件物品还析不出谐谱")?;
            let key = item.strip_prefix("base:").unwrap_or(&item);
            Ok((RESEARCH_ID, format!("register base:{key} {words}")))
        }
        (RESEARCH_ID, "unlock") => {
            research_need(arg).ok_or("未知研究项")?;
            Ok((RESEARCH_ID, format!("unlock {arg}")))
        }
        _ => Err("不认识的操作".into()),
    }
}
