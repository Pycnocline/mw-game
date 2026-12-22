//! 规则卡片到物品集合：从物品表取属性交给 `mw-filter` 判定，并在读档时重算。

use crate::industry::Industry;
use mw_filter::{ItemFacts, Rule};
use mw_items::{Category, ItemId};
use mw_mod_logistics::site::Pipes;

fn category(c: Category) -> &'static str {
    match c {
        Category::Tool => "tool",
        Category::Device => "device",
        Category::Block => "block",
        Category::Material => "material",
        Category::Other => "other",
    }
}

impl Industry {
    /// 按规则文本对整张物品表判定一次。
    pub(crate) fn select_items(&self, text: &str) -> Result<Vec<u32>, String> {
        let rule = Rule::parse(text).map_err(|e| format!("规则读不懂：{e:?}"))?;
        let items = self.items();
        Ok(rule.select(items.ids().map(|ItemId(id)| {
            let def = items.get(ItemId(id));
            let facts = ItemFacts {
                key: &def.key,
                name: &def.name,
                category: category(def.category),
                stack: def.max_stack,
                food: def.food.is_some(),
                tool: def.tool.is_some(),
            };
            (id, facts)
        })))
    }

    /// 读回存档里的规则，按当前物品表重算。读不懂的那一条丢掉。
    pub(crate) fn load_rules(&mut self, bytes: &[u8]) -> Result<(), String> {
        for (cell, slot, text) in Pipes::decode_rules(bytes)? {
            match self.select_items(&text) {
                Ok(ids) => self.pipes.restore_rule(cell, slot, text, ids),
                Err(e) => eprintln!("{cell:?} 的管线规则已丢弃：{e}"),
            }
        }
        Ok(())
    }
}
