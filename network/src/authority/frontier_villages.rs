//! `"frontier"` 预设下的聚落与 `mw-village` 幂等绑定（独立服务端入口）。
//!
//! 仅使用 `mw-sites` 只读空间契约 [`VillageBlueprintMeta`]；原 `standard` 小村流程完全不动。

use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_sites::{
    plan_settlement, sites_in_padded_rect, ExclusionSet, PlanCtx, Tier, VillageBlueprintMeta,
};
use mw_world::BlockPos;
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::terrain::LayeredTerrain;

/// 玩家距聚落这么近（格）时检查入住。
pub(super) const NEAR: i64 = 48;

/// 查询 `[x - NEAR, z - NEAR, x + NEAR, z + NEAR]` 内所有存活 `Tier 1A` 聚落的只读空间契约。
pub(super) fn nearby_village_metas(seed: i64, center_xz: [i64; 2]) -> Vec<VillageBlueprintMeta> {
    let terrain = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let exclusions = ExclusionSet::empty();
    let ctx = PlanCtx {
        seed,
        height: &terrain,
        climate: &climate,
        exclusions: &exclusions,
    };
    let [x, z] = center_xz;
    sites_in_padded_rect(&ctx, x - NEAR, z - NEAR, x + NEAR, z + NEAR)
        .into_iter()
        .filter(|s| s.tier == Tier::Village)
        .map(|s| plan_settlement(seed, &s, &terrain).meta)
        .collect()
}

/// 核验聚落全部验真锚点均已加载且方块名称匹配。
fn markers_match(st: &AuthorityState, meta: &VillageBlueprintMeta) -> bool {
    let Some((_, terrain)) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return false;
    };
    !meta.anchor_markers.is_empty()
        && meta.anchor_markers.iter().all(|&([x, y, z], kind)| {
            let p = BlockPos::new(x as i32, y as i32, z as i32);
            terrain.chunks.get(&p.chunk()).is_some_and(|chunk| {
                st.block_names
                    .get(chunk.get(p.local()).0 as usize)
                    .is_some_and(|n| kind.block_names().contains(&n.as_str()))
            })
        })
}

/// 在 `"frontier"` 预设下执行幂等聚落发现与村民入住。
pub(super) fn step_frontier_villages(st: &mut AuthorityState) -> Result<()> {
    let seed = st.angling.dim_seed(&st.cur_dim);
    for (_, feet) in st.online_positions() {
        let center = [feet[0].floor() as i64, feet[2].floor() as i64];
        for meta in nearby_village_metas(seed, center) {
            if st.wildlife.village.state.is_founded(meta.site_key) || !markers_match(st, &meta) {
                continue;
            }
            let mut moved_in = false;
            for plot in &meta.plots {
                if plot.bed_pos.is_none() && plot.workstation_pos.is_none() {
                    continue;
                }
                let [sx, sy, sz] = plot.spawn_pos;
                let mm = [sx * 1000 + 500, sy * 1000, sz * 1000 + 500].map(|v| v as i32);
                if let Ok(id) = st.wildlife.spawn_villager(mm) {
                    st.wildlife
                        .village
                        .state
                        .settle(id, [sx as i32, sy as i32, sz as i32]);
                    moved_in = true;
                }
            }
            if moved_in {
                st.wildlife.village.state.found(meta.site_key);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearby_metas_are_deterministic_and_complete() {
        let metas_a = nearby_village_metas(2026, [0, 0]);
        let metas_b = nearby_village_metas(2026, [0, 0]);
        assert_eq!(metas_a, metas_b);
        for m in &metas_a {
            assert!(!m.anchor_markers.is_empty());
            assert!(m
                .plots
                .iter()
                .any(|p| p.bed_pos.is_some() || p.workstation_pos.is_some()));
        }
    }
}
