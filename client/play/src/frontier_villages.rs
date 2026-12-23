//! `"frontier"` 预设下的聚落与 `mw-village` 幂等绑定（单机宿主入口）。
//!
//! 仅使用 `mw-sites` 只读空间契约 [`VillageBlueprintMeta`]；原 `standard` 小村流程完全不动。

use crate::game::VoxelGame;
use mw_sites::{
    plan_settlement, sites_in_padded_rect, ExclusionSet, PlanCtx, Tier, VillageBlueprintMeta,
};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::terrain::LayeredTerrain;

/// 玩家距聚落这么近（格）时检查入住。
pub(crate) const NEAR: i64 = 48;

/// 查询 `[x - NEAR, z - NEAR, x + NEAR, z + NEAR]` 内所有存活 `Tier 1A` 聚落的只读空间契约。
pub(crate) fn nearby_village_metas(seed: i64, center_xz: [i64; 2]) -> Vec<VillageBlueprintMeta> {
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

/// 核验聚落全部验真锚点均已加载且方块匹配（防止未加载区块或错误世界误触发）。
fn markers_match(game: &VoxelGame, meta: &VillageBlueprintMeta) -> bool {
    !meta.anchor_markers.is_empty()
        && meta.anchor_markers.iter().all(|&([x, y, z], kind)| {
            let at = BlockPos::new(x as i32, y as i32, z as i32);
            let got = game.dim.streamer.world().block(at);
            got.is_some()
                && kind
                    .block_names()
                    .iter()
                    .any(|name| game.registry.lookup(name) == got)
        })
}

/// 在 `"frontier"` 预设下执行幂等聚落发现与村民入住。
pub(crate) fn found_frontier_villages(game: &mut VoxelGame) {
    let p = game.player.body.pos;
    let center = [p.x.floor() as i64, p.z.floor() as i64];
    for meta in nearby_village_metas(game.seed(), center) {
        if game.dim.village.is_founded(meta.site_key) || !markers_match(game, &meta) {
            continue;
        }
        let mut moved_in = false;
        for plot in &meta.plots {
            if plot.bed_pos.is_none() && plot.workstation_pos.is_none() {
                continue;
            }
            let [sx, sy, sz] = plot.spawn_pos;
            let at = BlockPos::new(sx as i32, sy as i32, sz as i32);
            moved_in |= game.invite_villager(at).is_some();
        }
        if moved_in {
            game.dim.village.found(meta.site_key);
        }
    }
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
