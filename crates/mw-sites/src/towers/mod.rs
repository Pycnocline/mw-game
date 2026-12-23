//! Tier 1B 五座原创高塔与纵深地标原型调度与几何输出。
//!
//! 全部原型共享 `Tier::Tower`（`cell = 384`、`R_max = 40`、`min_dist = 200`，距村庄 `>= 64`），
//! 通过纯整数折算权重 `p_eff = p_orig × (384 / cell_orig)²` 按生态与距离门控确定性抽取。

mod beacon;
mod observatory;
mod skywatch;
mod spec;
mod viaduct_spire;

pub use spec::{
    select_tower_archetype, tower_age_profile, tower_bounds, tower_p_eff_permille, TowerArchetype,
    TowerParams, SKYWATCH_MIN_RADIUS, TOWER_WEIGHTS,
};

use crate::compile::ChunkOp;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_world::BlockId;
use mw_worldgen::terrain::HeightSource;
use std::collections::BTreeSet;

/// 单座高塔构建输出：全部写入操作、风化保护坐标与火源位置。
pub struct TowerOutput {
    /// 按 `(pass, y, z, x)` 排序的操作列表。
    pub ops: Vec<ChunkOp>,
    /// 受风化保护的功能坐标集合。
    pub protected: BTreeSet<[i64; 3]>,
    /// 火源坐标集合（周围避免积雪）。
    pub fires: Vec<[i64; 3]>,
}

impl TowerOutput {
    fn new() -> Self {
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
        xz: [i64; 2],
        top_y: i64,
        block: BlockId,
    ) {
        let g = height.surface(seed, xz[0], xz[1]).saturating_sub(2).max(1);
        for y in g..=top_y {
            self.set(Pass::Foundation, [xz[0], y, xz[1]], block, false);
        }
    }
}

/// 生成指定 Tier 1B 高塔的完整确定性操作集合。
pub fn build_tower_ops(
    seed: i64,
    site: &PlannedSite,
    arch: TowerArchetype,
    height: &dyn HeightSource,
    palette: &BlockPalette,
) -> TowerOutput {
    let mut out = TowerOutput::new();
    let p = TowerParams::from_site_id(site.id, arch);
    match arch {
        TowerArchetype::CantileverBeacon => {
            beacon::build_cantilever_beacon(seed, site, p, height, palette, &mut out)
        }
        TowerArchetype::SpiralObservatory => {
            observatory::build_spiral_observatory(seed, site, p, height, palette, &mut out)
        }
        TowerArchetype::CanyonViaduct => {
            viaduct_spire::build_canyon_viaduct(seed, site, p, height, palette, &mut out)
        }
        TowerArchetype::GeothermalSpire => {
            viaduct_spire::build_geothermal_spire(seed, site, p, height, palette, &mut out)
        }
        TowerArchetype::ChainSkywatch => {
            skywatch::build_chain_skywatch(seed, site, p, height, palette, &mut out)
        }
    }
    out.ops
        .sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
    out
}
