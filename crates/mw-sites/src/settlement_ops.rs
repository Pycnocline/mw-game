//! 聚落场地-图规划结果到 [`ChunkOp`] 的确定性栅格化入口。
//!
//! 委托给 [`crate::villages::build_village_ops`] 以保证五类生态自适应村庄原型与
//! [`crate::settlement::plan_settlement`] 的 `anchor_markers` 及地块契约严格一致。

use crate::compile::ChunkOp;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 将 `Tier::Village` 聚落规划栅格化为按 `(pass, y, z, x)` 排序的写入操作。
pub fn build_settlement_ops(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    palette: &BlockPalette,
) -> Vec<ChunkOp> {
    crate::villages::build_village_ops(seed, site, height, palette)
}
