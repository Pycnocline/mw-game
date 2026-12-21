//! 由代码直接给出的额外物品：冷却器的热锭、混合机的混合粉。
//!
//! 它们没有对应的分片条目，所以不从分片读，而是在这里追加到物品表尾部；物品表里已有同名物品则不重复追加。

use std::collections::BTreeSet;

use serde_json::Value;

use super::{cooler::hot_item_rows, mix_recipes::mix_item_rows, ShardReport};

/// 追加热锭与混合粉物品行，并记入 `report`。`shell_keys` 是已追加物品键的集合，用来避免重复。
pub(super) fn push_extra_items(
    items: &mut Vec<Value>,
    shell_keys: &mut BTreeSet<String>,
    is_known: &impl Fn(&str) -> bool,
    report: &mut ShardReport,
) {
    for (rows, hot) in [(hot_item_rows(), true), (mix_item_rows(), false)] {
        for row in rows {
            let key = row["key"].as_str().unwrap_or_default().to_owned();
            if is_known(&key) || !shell_keys.insert(key) {
                continue;
            }
            items.push(row);
            if hot {
                report.hot_items_added += 1;
            } else {
                report.mix_items_added += 1;
            }
        }
    }
}
