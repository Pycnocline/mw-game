//! 装配时合并多份物品、配方声明。编号与配方索引只分配一次。

use std::collections::HashSet;

use serde::Deserialize;

use crate::item::ItemFile;
use crate::recipe_data::{self, Entry};
use crate::{DataError, ItemDef, ItemRegistry, RecipeRegistry};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Insertion {
    through: String,
    before: String,
}

/// 生成注册表之前的物品与配方声明。默认不含任何条目。
#[derive(Default)]
pub struct Catalog {
    items: Vec<ItemDef>,
    recipes: Vec<Entry>,
}

impl Catalog {
    /// 追加一对 `{"items":[...]}`、`{"recipes":[...]}` 声明，可传空列表。
    /// 按传入顺序排列。文件顶层可选 `insert_before` 列表用于保留既有表序。
    /// 每项 `{"through":"a","before":"b"}` 把新表从上次分段后到 a（含）
    /// 的条目插在已有 b 之前，剩余条目追加到末尾，两表各自顺序保持不变。
    ///
    /// 拒绝重复标识、未知或逆序的分段。返回错误时两表都保持原样。
    /// 堆叠上限与配方有效性在 [`Self::build`] 中统一检查，以支持跨表引用。
    pub fn append(&mut self, items_json: &str, recipes_json: &str) -> Result<(), DataError> {
        let items: ItemFile = serde_json::from_str(items_json)?;
        let recipes: recipe_data::File = serde_json::from_str(recipes_json)?;
        let item_plan = plan(&self.items, &items.items, &items.insert_before, |d| &d.key)?;
        let recipe_plan = plan(
            &self.recipes,
            &recipes.recipes,
            &recipes.insert_before,
            |r| &r.id,
        )?;
        apply(&mut self.items, items.items, item_plan);
        apply(&mut self.recipes, recipes.recipes, recipe_plan);
        Ok(())
    }

    /// 分配物品编号，解析所有配方引用并建立索引。失败时不返回部分注册表。
    pub fn build(self) -> Result<(ItemRegistry, RecipeRegistry), DataError> {
        let items = ItemRegistry::from_defs(self.items)?;
        let mut recipes = RecipeRegistry::default();
        for entry in self.recipes {
            recipes.add(recipe_data::build(&items, entry)?)?;
        }
        Ok((items, recipes))
    }
}

// 先验证两份声明，再按最终插入位置和分段长度移动条目，无需复制注册表。
fn plan<T>(
    old: &[T],
    new: &[T],
    insertions: &[Insertion],
    key: fn(&T) -> &str,
) -> Result<Vec<(usize, usize)>, DataError> {
    let mut seen: HashSet<_> = old.iter().map(key).collect();
    for name in new.iter().map(key) {
        if !seen.insert(name) {
            return Err(DataError(format!("标识重复：{name}")));
        }
    }

    let mut plan = Vec::with_capacity(insertions.len());
    let (mut at, mut start) = (0, 0);
    for Insertion { through, before } in insertions {
        at += old[at..]
            .iter()
            .position(|entry| key(entry) == before)
            .ok_or_else(|| DataError(format!("目标标识不存在或逆序：{before}")))?;
        let count = new[start..]
            .iter()
            .position(|entry| key(entry) == through)
            .ok_or_else(|| DataError(format!("分段标识不存在或逆序：{through}")))?
            + 1;
        plan.push((at + start, count));
        start += count;
    }
    Ok(plan)
}

fn apply<T>(old: &mut Vec<T>, new: Vec<T>, plan: Vec<(usize, usize)>) {
    old.reserve(new.len());
    let mut rows = new.into_iter();
    for (at, count) in plan {
        old.splice(at..at, rows.by_ref().take(count));
    }
    old.extend(rows);
}
