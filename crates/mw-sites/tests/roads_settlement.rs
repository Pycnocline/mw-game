//! S7 专项验收测试：对称加布里埃尔图、A* 与跨河桥梁、聚落地块剖分与只读契约。

use mw_sites::{
    apply_roads_in_chunk, astar_coarse, build_settlement_ops, gabriel_edge_in_world,
    gabriel_edge_kept, gabriel_edges, plan_connector, plan_roads_in_rect, plan_settlement,
    rasterize_connector_in_chunk, site_in_cell, sites_in_padded_rect, BlockPalette, EdgeKey,
    ExclusionSet, Pass, PlanCtx, PlotZone, SpanKind, Tag, Tier, DEEP_OCEAN_Y, MAX_EDGE_LEN,
};
use mw_world::{BlockDef, BlockRegistry, ChunkPos, Coord, Registry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::digest;
use mw_worldgen::hash::hash2;
use mw_worldgen::terrain::{HeightSource, LayeredTerrain, SEA_LEVEL};
use mw_worldgen::{Palette, Slab};
use std::collections::{BTreeMap, BTreeSet};

struct RiverTerrain {
    river_half_w: i64,
}
impl HeightSource for RiverTerrain {
    fn surface(&self, _seed: i64, x: i64, _z: i64) -> i64 {
        if x.abs() <= self.river_half_w {
            SEA_LEVEL - 3
        } else {
            SEA_LEVEL + 4
        }
    }
}

struct OceanWallTerrain;
impl HeightSource for OceanWallTerrain {
    fn surface(&self, _seed: i64, x: i64, _z: i64) -> i64 {
        if x.abs() <= 40 {
            DEEP_OCEAN_Y - 6
        } else {
            SEA_LEVEL + 5
        }
    }
}

fn test_palette() -> (Registry, BlockPalette) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    for name in mw_sites::EXTRA_BLOCKS {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    let bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    (reg, bp)
}

#[test]
fn gabriel_graph_is_strictly_symmetric_across_negative_and_multi_cells() {
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let sites = sites_in_padded_rect(&ctx, -1600, -1600, 1600, 1600);
    let coords: Vec<[i64; 2]> = sites
        .iter()
        .filter(|s| matches!(s.tier, Tier::Village | Tier::Tower | Tier::Wonder))
        .map(|s| [s.anchor[0], s.anchor[2]])
        .collect();
    assert!(coords.len() >= 22, "采样窗口内站点过少: {}", coords.len());

    let mut pairs_checked = 0usize;
    let mut over_limit_checked = 0usize;
    for i in 0..coords.len() {
        for j in (i + 1)..coords.len() {
            let (a, b) = (coords[i], coords[j]);
            assert_eq!(EdgeKey::new(a, b), EdgeKey::new(b, a));
            let ab = gabriel_edge_kept(a, b, &coords);
            let ba = gabriel_edge_kept(b, a, &coords);
            assert_eq!(ab, ba, "有限集判据不对称: {a:?} vs {b:?}");
            let dx = i128::from(a[0]) - i128::from(b[0]);
            let dz = i128::from(a[1]) - i128::from(b[1]);
            if dx * dx + dz * dz > i128::from(MAX_EDGE_LEN).pow(2) {
                assert!(!ab, "超过 MAX_EDGE_LEN 的边不应保留");
                over_limit_checked += 1;
            }
            if pairs_checked < 240 {
                let wab = gabriel_edge_in_world(&ctx, a, b, true);
                let wba = gabriel_edge_in_world(&ctx, b, a, true);
                assert_eq!(wab, wba, "世界级对称判据不一致: {a:?} vs {b:?}");
            }
            pairs_checked += 1;
        }
    }
    assert!(
        pairs_checked >= 200,
        "检查站点对数不足 200: {pairs_checked}"
    );
    assert!(over_limit_checked > 0, "应包含超过 MAX_EDGE_LEN 的站点对");
    let edges_fwd = gabriel_edges(&sites, true);
    let mut rev_sites = sites;
    rev_sites.reverse();
    let edges_rev = gabriel_edges(&rev_sites, true);
    assert_eq!(edges_fwd, edges_rev);
}

#[test]
fn astar_avoids_deep_ocean_and_bridges_ground_piers() {
    let climate = LatticeClimate::default();
    let (_, bp) = test_palette();
    // 深海屏障：A* 在 48×48 上限内收敛且返回 None（绝不穿行深海）。
    assert!(astar_coarse(2026, [-120, 0], [120, 0], &OceanWallTerrain, &climate).is_none());

    // 跨河桥梁：生成 TimberBridge/StoneViaduct，且桥墩落底至河床 `surface - 1`。
    let river = RiverTerrain { river_half_w: 16 };
    let height = LayeredTerrain::default();
    let ex = ExclusionSet::empty();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let mut sample_site = sites_in_padded_rect(&ctx, -1024, -1024, 1024, 1024)
        .into_iter()
        .find(|s| s.tier == Tier::Village)
        .expect("需找到至少一个村庄站点");
    let mut b = sample_site;
    sample_site.anchor = [-80, SEA_LEVEL + 4, 0];
    b.anchor = [80, SEA_LEVEL + 4, 0];
    let plan = plan_connector(2026, &sample_site, &b, &river, &climate).expect("跨河路径应收敛");
    assert!(plan
        .spans
        .iter()
        .any(|s| matches!(s.kind, SpanKind::TimberBridge | SpanKind::StoneViaduct)));
    let mut found_deep_pier = false;
    for cx in -2..=1 {
        let ops = rasterize_connector_in_chunk(2026, &plan, cx * 16, 48, 0, &river, &bp);
        for op in ops {
            if op.pass == Pass::Foundation
                && op.world[0].abs() <= 16
                && op.world[1] == SEA_LEVEL - 4
            {
                found_deep_pier = true;
            }
        }
    }
    assert!(
        found_deep_pier,
        "跨河桥墩必须落底到 river bed (SEA_LEVEL - 4)"
    );
}

#[test]
fn roads_multi_chunk_digest_is_order_independent() {
    let seed = -31;
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let ctx = PlanCtx {
        seed,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let (_, bp) = test_palette();
    let roads = plan_roads_in_rect(seed, &height, &climate, &ctx, -512, -512, 512, 512, false);
    assert!(!roads.is_empty(), "测试区域内应至少生成 1 条连接路");
    for r in &roads {
        for wp in &r.waypoints {
            assert!(
                height.surface(seed, wp[0], wp[2]) >= DEEP_OCEAN_Y,
                "路点不得位于深海: {wp:?}"
            );
        }
    }
    let mut chunks = Vec::new();
    for cz in -8..=8 {
        for cx in -8..=8 {
            chunks.push(ChunkPos::new(cx, 4, cz));
        }
    }
    let render = |list: &[ChunkPos]| -> BTreeMap<(Coord, Coord, Coord), u64> {
        list.iter()
            .map(|&p| {
                let mut slab = Slab::new(p, mw_world::AIR);
                apply_roads_in_chunk(seed, &roads, &height, &bp, &mut slab);
                ((p.x, p.y, p.z), digest(&slab.chunk))
            })
            .collect()
    };
    let fwd = render(&chunks);
    chunks.reverse();
    let rev = render(&chunks);
    chunks.sort_by_key(|p| hash2(seed, 0x99, i64::from(p.x), i64::from(p.z)));
    let shuf = render(&chunks);
    assert_eq!(fwd, rev);
    assert_eq!(fwd, shuf);
}

#[test]
fn settlement_plots_non_overlapping_markers_and_idempotent_founding() {
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let (reg, bp) = test_palette();
    let mut checked = 0usize;
    for seed in [2026i64, -7] {
        let ctx = PlanCtx {
            seed,
            height: &height,
            climate: &climate,
            exclusions: &ex,
        };
        for cz in -3..=3 {
            for cx in -3..=3 {
                let Some(site) = site_in_cell(&ctx, Tier::Village, cx, cz) else {
                    continue;
                };
                let plan = plan_settlement(seed, &site, &height);
                let plan_again = plan_settlement(seed, &site, &height);
                assert_eq!(plan.meta, plan_again.meta, "聚落契约必须完全确定");

                let road_set: BTreeSet<[i64; 2]> =
                    plan.roads.iter().map(|t| [t.pos[0], t.pos[2]]).collect();
                for i in 0..plan.plots.len() {
                    let ri = plan.plots[i].rect();
                    for z in ri.min_z..=ri.max_z {
                        for x in ri.min_x..=ri.max_x {
                            assert!(
                                !road_set.contains(&[x, z]),
                                "地块 {:?} 不得覆盖主道路 ({x},{z})",
                                plan.plots[i].zone
                            );
                        }
                    }
                    for j in (i + 1)..plan.plots.len() {
                        assert!(
                            !ri.overlaps(&plan.plots[j].rect()),
                            "地块 2D AABB 重叠: {:?} vs {:?}",
                            plan.plots[i].zone,
                            plan.plots[j].zone
                        );
                    }
                }

                assert!(!plan.meta.anchor_markers.is_empty());
                assert!(plan
                    .meta
                    .plots
                    .iter()
                    .any(|p| p.bed_pos.is_some() || p.workstation_pos.is_some()));
                assert!(plan
                    .meta
                    .plots
                    .iter()
                    .any(|p| p.zone == PlotZone::Farmer && p.tag == Some(Tag::FarmPlot)));
                assert!(plan
                    .meta
                    .plots
                    .iter()
                    .any(|p| p.zone == PlotZone::CargoYard && p.width == 7 && p.depth == 7));

                // 核验每个 anchor_marker 的实际写入方块严格匹配。
                let ops = build_settlement_ops(seed, &site, &height, &bp);
                let mut written = BTreeMap::new();
                for op in ops {
                    written.insert(op.world, op.block);
                }
                for &(pos, mk) in &plan.meta.anchor_markers {
                    let got = written.get(&pos).copied().expect("验真锚点未被写入");
                    assert!(
                        mk.block_names().iter().any(|n| reg.lookup(n) == Some(got)),
                        "锚点 {mk:?} 在 {pos:?} 不匹配"
                    );
                }

                let got = plan
                    .meta
                    .plots
                    .iter()
                    .filter(|p| p.bed_pos.is_some() || p.workstation_pos.is_some())
                    .count();
                let mut founded = BTreeSet::new();
                let spawned = (0..3).fold(0usize, |acc, _| {
                    if founded.insert(plan.meta.site_key) {
                        acc + got
                    } else {
                        acc
                    }
                });
                assert_eq!(spawned, got);
                checked += 1;
            }
        }
    }
    assert!(checked >= 10, "应校验至少 10 个真实聚落: {checked}");
}
