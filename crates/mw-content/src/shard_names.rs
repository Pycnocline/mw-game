//! 工业与电力分片物品、机器壳的中文显示名。
//!
//! 名称表 `data/names-zh.json` 以物品键（不含 `base:` 前缀）为键。名称来自内容登记册的条目名，
//! 同名的多件物品（材料系列、档位）已加材料或档位限定词，保证显示名彼此不同。

use std::{collections::BTreeMap, sync::OnceLock};

const NAMES_JSON: &str = include_str!("../data/names-zh.json");

fn table() -> &'static BTreeMap<String, String> {
    static TABLE: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(NAMES_JSON).expect("names-zh.json 格式固定"))
}

/// 按物品键查中文显示名；表里没有时返回 `None`，调用方沿用键。
pub fn zh_name(key: &str) -> Option<&'static str> {
    table().get(key).map(String::as_str)
}

/// 名称表条目数。
pub fn len() -> usize {
    table().len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{shard::load_shard, shard_blocks::shell_blocks, shard_items::INDUSTRY_GROUPS};
    use std::collections::BTreeMap;

    #[test]
    fn every_shard_item_and_shell_has_a_distinct_chinese_name() {
        let mut seen: BTreeMap<&str, String> = BTreeMap::new();
        let mut keys = Vec::new();
        for g in INDUSTRY_GROUPS {
            for e in load_shard(g.json).unwrap().entries {
                let key = crate::shard_items::item_key(&e.id);
                // 归属玩法包的键由玩法包命名，不在本表里。
                if e.kind == "item"
                    && !crate::shard_alias::is_alias(key)
                    && !crate::shard_items::is_pack_owned(key)
                {
                    keys.push(key.to_owned());
                }
            }
        }
        keys.extend(shell_blocks().unwrap().into_iter().map(|s| s.key));
        // 物流与生物类后期占位方块的放置物品同样需要中文名（生物类首期的 91 个也在其中）。
        keys.extend(
            crate::logistics_blocks::later_blocks()
                .into_iter()
                .map(|b| b.key),
        );
        assert!(keys.len() > 700);
        for k in keys {
            let n = zh_name(&k).unwrap_or_else(|| panic!("缺少中文名 {k}"));
            assert!(!n.is_ascii(), "{k} 的名称 {n} 不含中文");
            if let Some(prev) = seen.insert(n, k.clone()) {
                panic!("显示名 {n} 重复：{prev} 与 {k}");
            }
        }
    }
}
