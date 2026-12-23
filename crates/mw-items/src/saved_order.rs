//! 按存档记下的物品顺序分配编号。
//!
//! 存档里有些数据按编号记物品。版本更新常在表中间插物品，编号一挪就会变成别的东西。
//! 因此宿主随档保存物品键表，读档时按它排表：旧键保持原编号，新物品排在最后，
//! 本版没有的键留一个占位物品，数据原样带着走。

use std::collections::{HashMap, HashSet};

use crate::{Catalog, Category, DataError, ItemDef, ItemRegistry, RecipeRegistry};

/// 物品键表的状态域。单机和服务端共用，只写在主维度：各维度共用一张物品表。
pub const ORDER_DOMAIN: &str = "host-item-order";

/// 把当前编号顺序编成 [`ORDER_DOMAIN`] 的内容。
pub fn encode_order(items: &ItemRegistry) -> Vec<u8> {
    let keys: Vec<&str> = items.ids().map(|id| items.get(id).key.as_str()).collect();
    keys.join("\n").into_bytes()
}

/// 读回 [`encode_order`] 的内容。
pub fn decode_order(bytes: &[u8]) -> Result<Vec<String>, DataError> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| DataError("存档的物品顺序不是文本".into()))?;
    Ok(text.lines().map(str::to_owned).collect())
}

impl Catalog {
    /// 同 [`Catalog::build`]，但 `saved[i]` 这个键固定得到编号 `i`。
    /// `saved` 为空时与 `build` 相同；键重复说明记录损坏，报错。
    pub fn build_ordered(
        mut self,
        saved: &[String],
    ) -> Result<(ItemRegistry, RecipeRegistry), DataError> {
        if !saved.is_empty() {
            self.reorder(saved)?;
        }
        self.build()
    }

    fn reorder(&mut self, saved: &[String]) -> Result<(), DataError> {
        let at: HashMap<&str, usize> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, d)| (d.key.as_str(), i))
            .collect();
        let mut seen = HashSet::new();
        let mut used = HashSet::new();
        let mut out = Vec::with_capacity(self.items.len().max(saved.len()));
        for key in saved {
            if !seen.insert(key.as_str()) {
                return Err(DataError(format!("存档的物品顺序里有重复键 {key}")));
            }
            if let Some(&i) = at.get(key.as_str()) {
                used.insert(i);
                out.push(self.items[i].clone());
                continue;
            }
            // 已并入别的物品的旧键：这个编号照目标物品用，键名保留以便原样写回。
            let merged = self.aliases.iter().position(|(alias, _)| alias == key);
            let target = merged.and_then(|a| at.get(self.aliases[a].1.as_str()));
            let mut def = match target {
                Some(&i) => self.items[i].clone(),
                None => unknown(key),
            };
            def.key.clone_from(key);
            out.push(def);
            if let Some(a) = merged {
                self.aliases.remove(a);
            }
        }
        let rest = self.items.iter().enumerate();
        out.extend(
            rest.filter(|(i, _)| !used.contains(i))
                .map(|(_, d)| d.clone()),
        );
        self.items = out;
        Ok(())
    }
}

/// 本版没有的物品：只占住编号和键名。
fn unknown(key: &str) -> ItemDef {
    ItemDef {
        key: key.to_owned(),
        name: format!("未知物品（{key}）"),
        category: Category::Other,
        max_stack: 999,
        color: 0x00ff_00ff,
        icon: None,
        expand: None,
        food: None,
        tool: None,
        armor: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog(keys: &[&str]) -> Catalog {
        let rows: Vec<String> = keys
            .iter()
            .map(|k| format!(r#"{{"key":"{k}","name":"{k}","category":"material"}}"#))
            .collect();
        let mut c = Catalog::default();
        c.append(
            &format!(r#"{{"items":[{}]}}"#, rows.join(",")),
            r#"{"recipes":[]}"#,
        )
        .unwrap();
        c
    }

    #[test]
    fn saved_ids_survive_inserted_and_removed_items() {
        let saved = ["a", "gone", "c"].map(String::from);
        let (items, _) = catalog(&["a", "new", "c"]).build_ordered(&saved).unwrap();
        let keys: Vec<_> = items.ids().map(|i| items.get(i).key.as_str()).collect();
        assert_eq!(keys, ["a", "gone", "c", "new"]);
    }

    #[test]
    fn a_merged_key_keeps_its_id_and_behaves_as_the_target() {
        let mut c = catalog(&["a", "b"]);
        c.alias("old_b", "b");
        let saved = ["old_b", "a"].map(String::from);
        let (items, _) = c.build_ordered(&saved).unwrap();
        assert_eq!(items.id("old_b").unwrap().0, 0);
        assert_eq!(items.get(items.id("old_b").unwrap()).name, "b");
        assert_eq!(items.id("b").unwrap().0, 2);
    }

    #[test]
    fn a_repeated_saved_key_is_rejected() {
        let saved = ["a", "a"].map(String::from);
        assert!(catalog(&["a"]).build_ordered(&saved).is_err());
    }
}
