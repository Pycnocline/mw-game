//! Tier 1A 五类生态与地形自适应活态村庄原型调度与公共构建上下文。
//!
//! 全部原型共享 `Tier::Village`（`cell = 512`、`R_max = 64`、`min_dist = 384`），
//! 与高塔距离 `>= 64`，与地牢入口距离 `>= 80`，与小屋距离 `>= 64`，避开出生保护圈 `r < 136`。
//! 在用村庄风化档位严格限定为 `Intact` 或 `LivedIn`，严禁 `Ruined`。

pub(crate) mod buildings;
mod cliff;
mod oasis;
mod river;
mod spec;
mod terraced;
mod tundra;
mod workshops;

pub use spec::{
    select_village_archetype, village_age_profile, village_bounds, VillageArchetype,
    VILLAGE_WEIGHTS,
};

use crate::compile::ChunkOp;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::settlement::plan_settlement;
use crate::sieve::PlannedSite;
use mw_world::BlockId;
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};
use std::collections::BTreeSet;

/// 单个村庄的构建输出：按绘制遍次排好的操作、受保护坐标与火源位置。
pub struct VillageOutput {
    /// 按 `(pass, y, z, x)` 排好的写入操作。
    pub ops: Vec<ChunkOp>,
    /// 受风化保护的门、床、工位、锚点与梯井坐标。
    pub protected: BTreeSet<[i64; 3]>,
    /// 火源坐标列表（周围不积雪）。
    pub fires: Vec<[i64; 3]>,
}

impl VillageOutput {
    pub(crate) fn new() -> Self {
        Self {
            ops: Vec::new(),
            protected: BTreeSet::new(),
            fires: Vec::new(),
        }
    }

    pub(crate) fn set(&mut self, pass: Pass, world: [i64; 3], block: BlockId, protect: bool) {
        if (1..255).contains(&world[1]) {
            self.ops.push(ChunkOp { pass, world, block });
            if protect {
                self.protected.insert(world);
            }
        }
    }

    pub(crate) fn fire(&mut self, world: [i64; 3], block: BlockId) {
        self.set(Pass::Fixtures, world, block, true);
        self.fires.push(world);
    }

    pub(crate) fn fill_col_to_ground(
        &mut self,
        seed: i64,
        height: &dyn HeightSource,
        x: i64,
        z: i64,
        top_y: i64,
        block: BlockId,
    ) {
        let surf = height.surface(seed, x, z);
        let bottom = if surf < SEA_LEVEL { surf - 1 } else { surf }.max(1);
        for y in bottom..=top_y.min(254) {
            self.set(Pass::Foundation, [x, y, z], block, false);
        }
    }

    pub(crate) fn clear_col(&mut self, x: i64, y0: i64, y1: i64, z: i64, air: BlockId) {
        for y in y0..=y1 {
            self.set(Pass::Excavate, [x, y, z], air, true);
        }
    }
}

/// 生成指定 Tier 1A 村庄的完整确定性写入操作与保护坐标。
pub fn build_village_output(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    palette: &BlockPalette,
) -> VillageOutput {
    let plan = plan_settlement(seed, site, height);
    let arch =
        VillageArchetype::from_u16(site.archetype).unwrap_or(VillageArchetype::TerracedHamlet);
    let mut out = VillageOutput::new();
    match arch {
        VillageArchetype::TerracedHamlet => {
            terraced::build(seed, site, &plan, height, palette, &mut out)
        }
        VillageArchetype::RiverBoardwalk => {
            river::build(seed, site, &plan, height, palette, &mut out)
        }
        VillageArchetype::OasisRingwell => {
            oasis::build(seed, site, &plan, height, palette, &mut out)
        }
        VillageArchetype::TundraHearthcamp => {
            tundra::build(seed, site, &plan, height, palette, &mut out)
        }
        VillageArchetype::CliffGallery => {
            cliff::build(seed, site, &plan, height, palette, &mut out)
        }
    }
    out.ops
        .sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
    out
}

/// 生成指定 Tier 1A 村庄的扁平 [`ChunkOp`] 列表（供 [`crate::settlement::build_settlement_ops`] 复用）。
pub fn build_village_ops(
    seed: i64,
    site: &PlannedSite,
    height: &dyn HeightSource,
    palette: &BlockPalette,
) -> Vec<ChunkOp> {
    build_village_output(seed, site, height, palette).ops
}
