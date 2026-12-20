//! 轨道升降塔内容组（`world-orbital-mining`）：工位与模块槽、作业距离范围、距离面板的候选列表、
//! 钻头按趟累计、矿团类型与物品 id 的对应。
//!
//! 单趟时序与调度沿用 [`crate::orbital`]（往返 2d+20 秒，带回 64 块）。全部整数运算，只依赖游戏时间。

use crate::orbital::{schedule, ClumpType, Trip};
use crate::Part;

/// 作业距离下限。
pub const MIN_DISTANCE: u32 = 1;
/// 作业距离上限。
pub const MAX_DISTANCE: u32 = 100;
/// 每消耗 1 个钻头对应的趟数。
pub const TRIPS_PER_DRILL_BIT: u64 = 8;
/// 采集模块提供的工位数。
pub const STATIONS_PER_COLLECTOR: u32 = 1;

/// 作业距离是否合法（1 至 100）。
pub fn distance_valid(d: u32) -> bool {
    (MIN_DISTANCE..=MAX_DISTANCE).contains(&d)
}

/// 装了 `collectors` 个采集模块时的工位数。
pub fn stations(collectors: u32) -> u32 {
    collectors.saturating_mul(STATIONS_PER_COLLECTOR)
}

/// 每个模块槽装一个功能模块：返回装得下的模块数（取槽数与模块数的较小者）。
pub fn modules_fitted(slots: u32, modules: u32) -> u32 {
    slots.min(modules)
}

/// 矿团类型下标 0..4 对应的矿块物品 id（a、b、c、d）。
pub fn chunk_item_id(kind: usize) -> Option<&'static str> {
    [
        "base:item_ore_chunk_clump_a",
        "base:item_ore_chunk_clump_b",
        "base:item_ore_chunk_clump_c",
        "base:item_ore_chunk_clump_d",
    ]
    .get(kind)
    .copied()
}

/// 矿团类型下标 0..4 对应的矿团材料物品 id。
pub fn material_item_id(kind: usize) -> Option<&'static str> {
    [
        "base:mat_clump_a",
        "base:mat_clump_b",
        "base:mat_clump_c",
        "base:mat_clump_d",
    ]
    .get(kind)
    .copied()
}

/// `trips` 趟累计消耗的整钻头数。
pub fn drill_bits_used(trips: u64) -> u64 {
    trips / TRIPS_PER_DRILL_BIT
}

/// `trips` 趟后不足 1 个钻头的余量，单位为趟（0 至 7）。
pub fn drill_bit_remainder(trips: u64) -> u64 {
    trips % TRIPS_PER_DRILL_BIT
}

/// 距离面板上的一行候选矿团类型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// 类型在类型表中的下标。
    pub index: usize,
    /// 类型名。
    pub name: String,
    /// 每轮比例，千分数：权重 × 1000 ÷ 候选权重和，向下取整。
    pub share_permille: u32,
    /// 成分及权重。
    pub comp: Vec<Part>,
}

/// 设定距离 `d` 时的候选列表：距离合法且落在类型适用范围、权重大于 0 的类型，按类型表顺序。
pub fn panel(types: &[ClumpType], d: u32) -> Vec<Candidate> {
    if !distance_valid(d) {
        return vec![];
    }
    let fits = |t: &ClumpType| t.weight > 0 && (t.range.0..=t.range.1).contains(&d);
    let total: u64 = types
        .iter()
        .filter(|t| fits(t))
        .map(|t| u64::from(t.weight))
        .sum();
    types
        .iter()
        .enumerate()
        .filter(|(_, t)| fits(t))
        .map(|(index, t)| Candidate {
            index,
            name: t.name.clone(),
            share_permille: (u64::from(t.weight) * 1000 / total) as u32,
            comp: t.comp.clone(),
        })
        .collect()
}

/// 一段时间内一个工位的作业汇总。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// 已完成的趟。
    pub trips: Vec<Trip>,
    /// 带回的矿块总数。
    pub blocks: u64,
    /// 累计消耗的整钻头数。
    pub bits_used: u64,
    /// 不足一个钻头的余量，单位为趟。
    pub bit_remainder: u64,
}

/// 单工位从 0 起到 `until_ms` 的作业汇总；距离变更只在下一趟出发前生效。
pub fn run_station(types: &[ClumpType], d0: u32, changes: &[(u64, u32)], until_ms: u64) -> Summary {
    let trips = schedule(types, d0, changes, until_ms);
    let n = trips.len() as u64;
    Summary {
        blocks: trips.iter().map(|t| u64::from(t.blocks)).sum(),
        bits_used: drill_bits_used(n),
        bit_remainder: drill_bit_remainder(n),
        trips,
    }
}
