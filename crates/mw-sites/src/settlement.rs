//! 引擎 C：场地-图聚落规划器（5 步地形顺应规划与只读 [`VillageBlueprintMeta`]）。
//!
//! 本模块不依赖 `mw-village`、不依赖渲染或区块加载；单机与独立服务端对同种子同站点
//! 调用 [`plan_settlement`] 必然得到逐位一致的空间契约。方块写入见 [`crate::settlement_ops`]。

pub use crate::settlement_ops::build_settlement_ops;
use crate::settlement_types::{
    build_zone_queue, candidate_slots, dir_vec, pick_anchor_kind, pick_base_rot, rotate_idx,
    SETTLE_SALT,
};
pub use crate::settlement_types::{
    MarkerKind, Plot, PlotMeta, PlotRect, PlotZone, Rot4, SettlementAnchorKind, SettlementPlan,
    SettlementRoadKind, SettlementRoadTile, Tag, VillageBlueprintMeta, SETTLEMENT_MAX_RADIUS,
};
use crate::sieve::PlannedSite;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};
use std::collections::BTreeSet;

fn anchor_markers_for(anchor: [i64; 3], kind: SettlementAnchorKind) -> Vec<([i64; 3], MarkerKind)> {
    let [ax, ay, az] = anchor;
    match kind {
        SettlementAnchorKind::WellSquare => vec![
            ([ax, ay, az], MarkerKind::WellWater),
            ([ax + 2, ay + 2, az], MarkerKind::BronzeBell),
        ],
        SettlementAnchorKind::BellPavilion => vec![([ax, ay + 2, az], MarkerKind::BronzeBell)],
        SettlementAnchorKind::OasisPool => vec![([ax, ay, az], MarkerKind::OasisPool)],
        SettlementAnchorKind::Dock => vec![([ax, ay + 1, az], MarkerKind::DockPlank)],
        SettlementAnchorKind::TundraHearth => vec![([ax, ay + 1, az], MarkerKind::HearthCampfire)],
    }
}

/// 5 步纯整数场地-图聚落规划（零区块加载，供 `SiteStage` 与双端宿主共用）。
pub fn plan_settlement(seed: i64, site: &PlannedSite, height: &dyn HeightSource) -> SettlementPlan {
    let [ax, ay, az] = site.anchor;
    let base_rot = pick_base_rot(seed, site, height);
    let anchor_kind = pick_anchor_kind(site);
    let plaza = PlotRect {
        min_x: ax - 3,
        min_z: az - 3,
        max_x: ax + 3,
        max_z: az + 3,
    };
    let h_br = hash3_versioned(1, seed, SETTLE_SALT + 1, site.cell[0], 0, site.cell[1]);
    let branch_count = 3 + below(h_br, 2) as usize;
    let branch_len = 24;
    let branches: Vec<Rot4> = (0..branch_count).map(|i| rotate_idx(base_rot, i)).collect();
    let mut roads = Vec::new();
    let mut road_xz = BTreeSet::new();
    for &br in &branches {
        let (dx, dz) = dir_vec(br);
        let (px, pz) = (-dz, dx);
        let mut prev_h = ay;
        for step in 4..=branch_len {
            let (cx, cz) = (ax + dx * step, az + dz * step);
            let surf = height.surface(seed, cx, cz);
            let kind = if surf < SEA_LEVEL {
                SettlementRoadKind::Boardwalk
            } else if (surf - prev_h).abs() > 1 {
                SettlementRoadKind::Stepped
            } else {
                SettlementRoadKind::Path
            };
            let ry = if kind == SettlementRoadKind::Boardwalk {
                SEA_LEVEL + 1
            } else {
                surf
            };
            prev_h = surf;
            for w in -1..=1i64 {
                let (rx, rz) = (cx + px * w, cz + pz * w);
                if road_xz.insert([rx, rz]) {
                    roads.push(SettlementRoadTile {
                        pos: [rx, ry, rz],
                        kind,
                    });
                }
            }
        }
    }
    let mut plots = vec![Plot {
        origin: [plaza.min_x, ay, plaza.min_z],
        rot: base_rot,
        width: 7,
        depth: 7,
        frontage_y: ay,
        zone: PlotZone::Anchor,
        bed_pos: None,
        workstation_pos: None,
        spawn_pos: [ax, ay + 1, az + 2],
        tag: Some(Tag::CivicAnchor),
    }];
    let hits_road = |r: PlotRect| {
        (r.min_z..=r.max_z).any(|z| (r.min_x..=r.max_x).any(|x| road_xz.contains(&[x, z])))
    };
    let wet_plot = |r: PlotRect| {
        [
            [r.min_x, r.min_z],
            [r.max_x, r.min_z],
            [r.min_x, r.max_z],
            [r.max_x, r.max_z],
        ]
        .iter()
        .filter(|c| height.surface(seed, c[0], c[1]) < SEA_LEVEL - 1)
        .count()
            >= 2
    };
    let limit = PlotRect {
        min_x: ax - SETTLEMENT_MAX_RADIUS,
        min_z: az - SETTLEMENT_MAX_RADIUS,
        max_x: ax + SETTLEMENT_MAX_RADIUS,
        max_z: az + SETTLEMENT_MAX_RADIUS,
    };
    for (zone, w, d, tag) in build_zone_queue(seed, site) {
        let slots = candidate_slots(site.anchor, base_rot, &branches, branch_len, w, d);
        let picked = slots.into_iter().find(|(r, _)| {
            r.min_x >= limit.min_x
                && r.max_x <= limit.max_x
                && r.min_z >= limit.min_z
                && r.max_z <= limit.max_z
                && !hits_road(*r)
                && !plots.iter().any(|p| p.rect().overlaps(r))
                && !wet_plot(*r)
        });
        let Some((rect, rot)) = picked else {
            continue;
        };
        let mid_x = (rect.min_x + rect.max_x).div_euclid(2);
        let mid_z = (rect.min_z + rect.max_z).div_euclid(2);
        let fy = height.surface(seed, mid_x, mid_z).clamp(16, 220);
        let bed_pos = (zone == PlotZone::Home).then_some([mid_x, fy + 1, mid_z]);
        let workstation_pos = matches!(
            zone,
            PlotZone::Farmer | PlotZone::Mason | PlotZone::Smith | PlotZone::Peddler
        )
        .then_some([mid_x, fy + 1, mid_z]);
        plots.push(Plot {
            origin: [rect.min_x, fy, rect.min_z],
            rot,
            width: w,
            depth: d,
            frontage_y: fy,
            zone,
            bed_pos,
            workstation_pos,
            spawn_pos: [rect.min_x + 1, fy + 1, rect.min_z + 1],
            tag,
        });
    }
    let meta = VillageBlueprintMeta {
        site_key: site.cell,
        archetype: anchor_kind as u16,
        anchor_markers: anchor_markers_for(site.anchor, anchor_kind),
        plots: plots.iter().map(Plot::to_meta).collect(),
    };
    SettlementPlan {
        meta,
        anchor_kind,
        base_rot,
        plaza,
        roads,
        plots,
    }
}
