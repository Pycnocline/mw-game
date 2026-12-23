//! 材料清单与缺料汇总。

use super::transform::Placed;
use mw_coord::Coord;
use std::collections::BTreeMap;

/// 一格相对世界的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellStatus {
    /// 已放对。
    Correct,
    /// 该处是空的。
    Missing,
    /// 该处放了别的方块。
    Wrong,
}

/// 比较蓝图期望的方块与世界里实际的方块。
pub fn status_of(expected: &str, actual: Option<&str>) -> CellStatus {
    match actual {
        None => CellStatus::Missing,
        Some(a) if a == expected => CellStatus::Correct,
        Some(_) => CellStatus::Wrong,
    }
}

/// 材料清单一行：需要、已放置、背包中有、仓库中有。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialRow {
    /// 方块 id。
    pub block: String,
    /// 需要。
    pub need: u32,
    /// 已放置（世界里放对的）。
    pub placed: u32,
    /// 背包中有。
    pub in_backpack: u32,
    /// 仓库中有。
    pub in_warehouse: u32,
}

/// 生成四列材料清单，按方块 id 排序。
pub fn material_rows<F>(
    plan: &[Placed],
    world: F,
    backpack: &BTreeMap<String, u32>,
    warehouse: &BTreeMap<String, u32>,
) -> Vec<MaterialRow>
where
    F: Fn([Coord; 3]) -> Option<String>,
{
    let mut rows: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    for p in plan {
        let r = rows.entry(p.block.as_str()).or_default();
        r.0 += 1;
        if status_of(&p.block, world(p.pos).as_deref()) == CellStatus::Correct {
            r.1 += 1;
        }
    }
    rows.into_iter()
        .map(|(b, (need, placed))| MaterialRow {
            block: b.to_owned(),
            need,
            placed,
            in_backpack: backpack.get(b).copied().unwrap_or(0),
            in_warehouse: warehouse.get(b).copied().unwrap_or(0),
        })
        .collect()
}

/// 导出采购清单：还差的数量 = 需要 - 已放置 - 背包 - 仓库，不足才列出。
pub fn purchase_list(rows: &[MaterialRow]) -> Vec<(String, u32)> {
    rows.iter()
        .filter_map(|r| {
            let gap = r
                .need
                .saturating_sub(r.placed + r.in_backpack + r.in_warehouse);
            (gap > 0).then(|| (r.block.clone(), gap))
        })
        .collect()
}

/// 缺料汇总：每种方块在世界里的缺口（缺失与放错的格数）。
pub fn shortfall<F>(plan: &[Placed], world: F) -> BTreeMap<String, u32>
where
    F: Fn([Coord; 3]) -> Option<String>,
{
    let mut out = BTreeMap::new();
    for p in plan {
        if status_of(&p.block, world(p.pos).as_deref()) != CellStatus::Correct {
            *out.entry(p.block.clone()).or_insert(0) += 1;
        }
    }
    out
}
