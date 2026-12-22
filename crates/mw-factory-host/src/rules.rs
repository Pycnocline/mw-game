//! 规则卡片到物品集合：从物品表取属性交给 `mw-filter` 判定，并在读档时重算。

use crate::industry::Industry;
use mw_filter::{ItemFacts, Rule, SCRIPT_PREFIX};
use mw_items::{ItemId, ItemRegistry};
use mw_mod_logistics::site::Pipes;

impl Industry {
    /// 按卡片规则对整张物品表判定一次。面件、直插件和控制器只收卡片规则。
    pub(crate) fn select_items(&self, text: &str) -> Result<Vec<u32>, String> {
        if text.starts_with(SCRIPT_PREFIX) {
            return Err("这里只支持卡片规则".into());
        }
        select_rule(self.items(), text)
    }

    /// 读回存档里的规则，按当前物品表重算。读不懂的那一条丢掉。
    pub(crate) fn load_rules(&mut self, bytes: &[u8]) -> Result<(), String> {
        for (cell, slot, text) in Pipes::decode_rules(bytes)? {
            match select_rule(self.items(), &text) {
                Ok(ids) => self.pipes.restore_rule(cell, slot, text, ids),
                Err(e) => eprintln!("{cell:?} 的管线规则已丢弃：{e}"),
            }
        }
        Ok(())
    }
}

/// 对整张物品表判定一条管线规则：卡片规则原文，或 [`SCRIPT_PREFIX`] 开头的脚本。
/// 返回放行的物品编号。界面用它预览和报错，设置与读档走同一个判定。
pub fn select_rule(items: &ItemRegistry, text: &str) -> Result<Vec<u32>, String> {
    let facts = items.ids().map(|ItemId(id)| {
        let def = items.get(ItemId(id));
        let facts = ItemFacts {
            key: &def.key,
            name: &def.name,
            category: def.category.id(),
            stack: def.max_stack,
            food: def.food.is_some(),
            tool: def.tool.is_some(),
        };
        (id, facts)
    });
    match text.strip_prefix(SCRIPT_PREFIX) {
        Some(source) => run_script(source, facts),
        None => {
            // 规则原文按行存档，控制字符会把存档行弄坏。脚本只用在管线上，那里按长度存。
            if text.chars().any(char::is_control) {
                return Err("规则里有控制字符".into());
            }
            let rule = Rule::parse(text).map_err(|e| format!("规则读不懂：{e:?}"))?;
            Ok(rule.select(facts))
        }
    }
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn run_script<'a>(
    source: &str,
    items: impl Iterator<Item = (u32, ItemFacts<'a>)>,
) -> Result<Vec<u32>, String> {
    mw_script::select(source, items).map_err(|e| e.to_string())
}

/// 浏览器目标编不进脚本虚拟机；安卓还没接原生工具链。
#[cfg(any(target_arch = "wasm32", target_os = "android"))]
fn run_script<'a>(
    _: &str,
    _: impl Iterator<Item = (u32, ItemFacts<'a>)>,
) -> Result<Vec<u32>, String> {
    Err("这个版本不支持脚本规则".into())
}
