//! 修复台碎片、样板箱与工具属性提示。

use std::collections::{BTreeMap, BTreeSet};

use super::LaterTool;
use crate::cast::Pool;
use crate::material::MaterialTable;
use crate::tool::Part;

/// 一个材料的碎片 4 个熔成 1 份材料。
pub const SHARDS_PER_UNIT: u32 = 4;

/// 拆解失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShardError {
    /// 部件没有损坏，不能拆解。
    NotBroken,
}

/// 碎片背包：按材料分别计数。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ShardBag {
    count: BTreeMap<String, u32>,
}

impl ShardBag {
    /// 在修复台拆解一个已损坏的部件，得到 1 个该材质的碎片。
    pub fn dismantle(&mut self, material: &str, part_broken: bool) -> Result<(), ShardError> {
        if !part_broken {
            return Err(ShardError::NotBroken);
        }
        *self.count.entry(material.to_owned()).or_insert(0) += 1;
        Ok(())
    }

    /// 某材料的碎片数。
    pub fn count(&self, material: &str) -> u32 {
        self.count.get(material).copied().unwrap_or(0)
    }

    /// 把某材料的碎片按 4 换 1 熔进熔池，余数留在背包；返回熔入的份数。
    pub fn smelt(&mut self, pool: &mut Pool, material: &str) -> u32 {
        let n = self.count(material);
        let units = n / SHARDS_PER_UNIT;
        if units > 0 {
            pool.melt(material, units);
            let left = n % SHARDS_PER_UNIT;
            if left == 0 {
                self.count.remove(material);
            } else {
                self.count.insert(material.to_owned(), left);
            }
        }
        units
    }
}

/// 样板箱只接纸样与铸模；按部件分页，页名是标识里 `pattern_` 或 `mold_` 之后的部分。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PatternChest {
    items: BTreeSet<String>,
}

/// 样板箱某一页的页名；不是纸样或铸模标识返回 `None`。
pub fn chest_page(id: &str) -> Option<&str> {
    id.strip_prefix("base:pattern_")
        .or_else(|| id.strip_prefix("base:mold_"))
}

impl PatternChest {
    /// 放入一件；不是纸样或铸模则拒绝，返回 `false`。
    pub fn insert(&mut self, id: &str) -> bool {
        if chest_page(id).is_none() {
            return false;
        }
        self.items.insert(id.to_owned());
        true
    }

    /// 某页里已有的标识。
    pub fn page(&self, name: &str) -> Vec<&str> {
        self.items
            .iter()
            .map(String::as_str)
            .filter(|id| chest_page(id) == Some(name))
            .collect()
    }

    /// 对照期望清单，列出缺失的标识（显示已有与缺失用）。
    pub fn missing<'a>(&self, expected: &'a [String]) -> Vec<&'a str> {
        expected
            .iter()
            .map(String::as_str)
            .filter(|id| !self.items.contains(*id))
            .collect()
    }
}

/// 属性提示里的一行：一个部件的材质与特性。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartTip {
    /// 部件种类。
    pub part: Part,
    /// 材质键名。
    pub material: String,
    /// 该材质的特性键名。
    pub traits: Vec<String>,
}

/// 按住功能键显示的逐部件提示，以及整件工具的耐久；材质不在表里返回 `None`。
pub fn tooltip(tool: &LaterTool, table: &MaterialTable) -> Option<(Vec<PartTip>, u32)> {
    let stats = tool.stats(table)?;
    let tip = |part, key: &str| {
        table.get(key).map(|m| PartTip {
            part,
            material: key.to_owned(),
            traits: m.traits.clone(),
        })
    };
    let tips = vec![
        tip(Part::Blade, &tool.blade)?,
        tip(Part::Handle, &tool.handle)?,
        tip(Part::Binding, &tool.binding)?,
    ];
    Some((tips, stats.durability))
}
