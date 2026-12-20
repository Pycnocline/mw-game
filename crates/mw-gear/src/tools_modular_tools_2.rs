//! 刃部物品：7 种形状 × 9 种材料，共 63 个，标识 `base:blade_{形状}_{材料}`。
//! 刃部决定硬度等级、效率、基础耐久和特性，数值取自材料表；这里负责标识的
//! 生成与解析、从刃部组装工具、浇铸刃部。纯整数。

use crate::cast::Pool;
use crate::material::MaterialTable;
use crate::tool::{Part, Shape, ToolParts};

/// 九种材料键名，按登记册顺序（档位升序）。
pub const MATERIALS: [&str; 9] = [
    "wood",
    "flint",
    "bone",
    "bronze",
    "iron",
    "steel",
    "nickel_steel",
    "titanium",
    "tungsten",
];

/// 刃部标识：`base:blade_{形状}_{材料}`。
pub fn blade_id(shape: Shape, material: &str) -> String {
    format!("base:blade_{}_{material}", shape.key())
}

/// 解析刃部标识，形状或材料不认识返回 `None`。
pub fn parse_blade_id(id: &str) -> Option<(Shape, &'static str)> {
    let rest = id.strip_prefix("base:blade_")?;
    Shape::ALL.into_iter().find_map(|s| {
        let m = rest.strip_prefix(s.key())?.strip_prefix('_')?;
        MATERIALS.into_iter().find(|&k| k == m).map(|k| (s, k))
    })
}

/// 全部 63 个刃部标识，形状在外、材料在内。
pub fn all_blade_ids() -> Vec<String> {
    Shape::ALL
        .into_iter()
        .flat_map(|s| MATERIALS.into_iter().map(move |m| blade_id(s, m)))
        .collect()
}

/// 刃部的最终数值，等于材料数值，与形状无关。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BladeStats {
    /// 工艺档位 0 至 5。
    pub tier: u8,
    /// 硬度等级。
    pub hardness: u8,
    /// 效率。
    pub efficiency: u32,
    /// 基础耐久。
    pub durability: u32,
    /// 特性键名。
    pub traits: Vec<String>,
}

/// 查刃部的数值；标识不认识或材料表里没有该材料返回 `None`。
pub fn blade_stats(table: &MaterialTable, id: &str) -> Option<BladeStats> {
    let (_, key) = parse_blade_id(id)?;
    let m = table.get(key)?;
    Some(BladeStats {
        tier: m.tier,
        hardness: m.hardness,
        efficiency: m.efficiency,
        durability: m.durability,
        traits: m.traits.clone(),
    })
}

/// 用刃部标识加握柄、箍件材料组装工具部件。
pub fn parts_from_blade(blade: &str, handle: &str, binding: &str) -> Option<ToolParts> {
    let (shape, key) = parse_blade_id(blade)?;
    Some(ToolParts {
        shape,
        blade: key.to_string(),
        handle: handle.to_string(),
        binding: binding.to_string(),
    })
}

/// 从熔池浇一个刃部（用量见 [`Part::Blade`]），成功返回刃部标识，不足或形状无效不动熔池。
pub fn cast_blade(pool: &mut Pool, shape: Shape, material: &str) -> Option<String> {
    let key = MATERIALS.into_iter().find(|&k| k == material)?;
    pool.cast(key, Part::Blade).then(|| blade_id(shape, key))
}
