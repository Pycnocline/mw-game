//! 路网地形感知粗网格 A* 与整数 Chaikin 平滑。

use crate::plan::Tier;
use crate::roads::{
    connector_id, ConnectorPlan, EdgeKey, RoadSpan, RoadsideAnchor, RoadsideKind, SpanKind,
};
use crate::sieve::PlannedSite;
use crate::water_adapt::NAVIGABLE_SOFFIT_Y;
use mw_worldgen::biome::Biome;
use mw_worldgen::climate::ClimateSource;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// 粗网格默认步长（格）。
pub const COARSE_STEP: i64 = 16;
/// 粗网格单边硬上限（`48 × 48 = 2304` 节点）。
pub const MAX_GRID_SIDE: usize = 48;
/// 边包围盒外扩寻路窗口（格）。
pub const WINDOW_PAD: i64 = 32;
/// 深海判定高度线（严格低于此高度禁止道路跨越）。
pub const DEEP_OCEAN_Y: i64 = SEA_LEVEL - 8;

/// 纯整数两轮 `1:3` Chaikin 折角平滑，保持首尾端点不变。
pub fn smooth_chaikin_int(input: &[[i64; 2]], passes: usize) -> Vec<[i64; 2]> {
    let mut pts = input.to_vec();
    for _ in 0..passes {
        if pts.len() < 3 {
            break;
        }
        let mut next = Vec::with_capacity(pts.len() * 2);
        next.push(pts[0]);
        for w in pts.windows(2) {
            let (p, q) = (w[0], w[1]);
            let q1 = [
                (3 * i128::from(p[0]) + i128::from(q[0])).div_euclid(4) as i64,
                (3 * i128::from(p[1]) + i128::from(q[1])).div_euclid(4) as i64,
            ];
            let q2 = [
                (i128::from(p[0]) + 3 * i128::from(q[0])).div_euclid(4) as i64,
                (i128::from(p[1]) + 3 * i128::from(q[1])).div_euclid(4) as i64,
            ];
            if next.last() != Some(&q1) {
                next.push(q1);
            }
            if next.last() != Some(&q2) {
                next.push(q2);
            }
        }
        let last = *pts.last().unwrap();
        if next.last() != Some(&last) {
            next.push(last);
        }
        pts = next;
    }
    pts
}

fn biome_penalty(b: Biome) -> i64 {
    match b {
        Biome::Wetland | Biome::SnowRidge => 20,
        Biome::RedSand | Biome::Tundra | Biome::Highland => 10,
        _ => 0,
    }
}

/// 在受限粗网格（上限 `48 × 48`）内执行纯整数地形感知 A*。
///
/// 若起终点被深海完全隔断则返回 `None`，绝不生成穿行深海的路径。
pub fn astar_coarse(
    seed: i64,
    start: [i64; 2],
    goal: [i64; 2],
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
) -> Option<Vec<[i64; 2]>> {
    let min_x = start[0].min(goal[0]).saturating_sub(WINDOW_PAD);
    let max_x = start[0].max(goal[0]).saturating_add(WINDOW_PAD);
    let min_z = start[1].min(goal[1]).saturating_sub(WINDOW_PAD);
    let max_z = start[1].max(goal[1]).saturating_add(WINDOW_PAD);
    let span = (max_x - min_x).max(max_z - min_z).max(COARSE_STEP);
    let step = COARSE_STEP.max((span + (MAX_GRID_SIDE as i64 - 2)) / (MAX_GRID_SIDE as i64 - 1));
    let nx = (((max_x - min_x) / step) + 1).min(MAX_GRID_SIDE as i64) as usize;
    let nz = (((max_z - min_z) / step) + 1).min(MAX_GRID_SIDE as i64) as usize;
    let world = |ix: usize, iz: usize| [min_x + ix as i64 * step, min_z + iz as i64 * step];
    let to_idx = |p: [i64; 2]| -> (usize, usize) {
        let ix = ((p[0] - min_x + step / 2).div_euclid(step)).clamp(0, nx as i64 - 1) as usize;
        let iz = ((p[1] - min_z + step / 2).div_euclid(step)).clamp(0, nz as i64 - 1) as usize;
        (ix, iz)
    };
    let (sx, sz) = to_idx(start);
    let (gx, gz) = to_idx(goal);
    let total = nx * nz;
    let mut heights = vec![i64::MIN; total];
    let mut bpen = vec![i64::MIN; total];
    let mut sample_h = |k: usize| -> i64 {
        if heights[k] == i64::MIN {
            let [wx, wz] = world(k % nx, k / nx);
            heights[k] = height.surface(seed, wx, wz);
        }
        heights[k]
    };
    let mut sample_b = |k: usize| -> i64 {
        if bpen[k] == i64::MIN {
            let [wx, wz] = world(k % nx, k / nx);
            bpen[k] = biome_penalty(climate.biome(seed, wx, wz));
        }
        bpen[k]
    };
    let mut g_score = vec![i64::MAX; total];
    let mut came = vec![usize::MAX; total];
    let mut closed = vec![false; total];
    let mut open = BinaryHeap::<Reverse<(i64, i64, usize, usize)>>::new();
    let h_est = |ix: usize, iz: usize| 10 * (ix.abs_diff(gx) as i64 + iz.abs_diff(gz) as i64);
    g_score[sz * nx + sx] = 0;
    open.push(Reverse((h_est(sx, sz), 0, sz, sx)));
    let mut found = false;
    while let Some(Reverse((_, g, z, x))) = open.pop() {
        let cur = z * nx + x;
        if closed[cur] {
            continue;
        }
        closed[cur] = true;
        if x == gx && z == gz {
            found = true;
            break;
        }
        let hc = sample_h(cur);
        for (dx, dz) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
            let (nx_i, nz_i) = (x as i64 + dx, z as i64 + dz);
            if nx_i < 0 || nz_i < 0 || nx_i >= nx as i64 || nz_i >= nz as i64 {
                continue;
            }
            let (ux, uz) = (nx_i as usize, nz_i as usize);
            let ni = uz * nx + ux;
            if closed[ni] {
                continue;
            }
            let hn = sample_h(ni);
            if !(ux == gx && uz == gz) && hn < DEEP_OCEAN_Y {
                continue;
            }
            let dh = (hn - hc).abs().min(32);
            let water_pen = if hn < SEA_LEVEL { 60 } else { 0 };
            let move_cost = 10 + 2 * dh * dh + water_pen + sample_b(ni);
            let ng = g.saturating_add(move_cost);
            if ng < g_score[ni] {
                g_score[ni] = ng;
                came[ni] = cur;
                open.push(Reverse((ng.saturating_add(h_est(ux, uz)), ng, uz, ux)));
            }
        }
    }
    if !found {
        return None;
    }
    let mut rev = Vec::new();
    let mut cur = gz * nx + gx;
    while cur != usize::MAX {
        rev.push(world(cur % nx, cur / nx));
        if cur == sz * nx + sx {
            break;
        }
        cur = came[cur];
    }
    rev.reverse();
    if let Some(first) = rev.first_mut() {
        *first = start;
    }
    if let Some(last) = rev.last_mut() {
        *last = goal;
    }
    Some(rev)
}

fn classify_span(
    p: [i64; 3],
    q: [i64; 3],
    surf_p: i64,
    surf_q: i64,
    major: bool,
    biome: Biome,
) -> SpanKind {
    if surf_p < SEA_LEVEL || surf_q < SEA_LEVEL {
        let deep = surf_p < SEA_LEVEL - 3 || surf_q < SEA_LEVEL - 3;
        if deep || matches!(biome, Biome::Highland | Biome::SnowRidge) {
            SpanKind::StoneViaduct
        } else {
            SpanKind::TimberBridge
        }
    } else if (p[1] - q[1]).abs() > 2 {
        SpanKind::SteppedSwitchback
    } else if major || matches!(biome, Biome::RedSand | Biome::Highland) {
        SpanKind::CobbleRoad
    } else {
        SpanKind::Trail
    }
}

/// 由一对已规范化的存活站点规划单条平滑连接路；起终点被深海隔断时返回 `None`。
pub fn plan_connector(
    seed: i64,
    a: &PlannedSite,
    b: &PlannedSite,
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
) -> Option<ConnectorPlan> {
    let key = EdgeKey::new([a.anchor[0], a.anchor[2]], [b.anchor[0], b.anchor[2]]);
    let coarse = astar_coarse(seed, key.0, key.1, height, climate)?;
    let smoothed = smooth_chaikin_int(&coarse, 2);
    let mut waypoints = Vec::with_capacity(smoothed.len());
    let mut surfs = Vec::with_capacity(smoothed.len());
    for p in smoothed {
        let s = height.surface(seed, p[0], p[1]);
        surfs.push(s);
        let y = if s < SEA_LEVEL {
            NAVIGABLE_SOFFIT_Y + 1
        } else {
            s
        };
        waypoints.push([p[0], y, p[1]]);
    }
    let major = matches!(a.tier, Tier::Wonder | Tier::Tower)
        || matches!(b.tier, Tier::Wonder | Tier::Tower);
    let id = connector_id(seed, key);
    let mut spans: Vec<RoadSpan> = Vec::new();
    let mut markers = Vec::new();
    let mut dist_acc: i64 = 0;
    let mut next_mark: i64 = 48 + below(id, 33) as i64;
    for i in 0..waypoints.len().saturating_sub(1) {
        let (wp, wq) = (waypoints[i], waypoints[i + 1]);
        let biome = climate.biome(seed, wp[0], wp[2]);
        let kind = classify_span(wp, wq, surfs[i], surfs[i + 1], major, biome);
        if let Some(last) = spans
            .last_mut()
            .filter(|s| s.kind == kind && s.end_idx == i)
        {
            last.end_idx = i + 1;
        } else {
            spans.push(RoadSpan {
                start_idx: i,
                end_idx: i + 1,
                kind,
            });
        }
        dist_acc += (wq[0] - wp[0]).abs().max((wq[2] - wp[2]).abs());
        if dist_acc >= next_mark
            && !matches!(kind, SpanKind::TimberBridge | SpanKind::StoneViaduct)
            && i + 1 < waypoints.len() - 1
        {
            let h = hash3_versioned(1, seed, 0x524D_0001, wq[0], 0, wq[2]);
            let mk = if below(h, 2) == 0 {
                RoadsideKind::Cairn
            } else {
                RoadsideKind::LanternPost
            };
            markers.push(RoadsideAnchor { pos: wq, kind: mk });
            dist_acc = 0;
            next_mark = 48 + below(h, 33) as i64;
        }
    }
    Some(ConnectorPlan {
        id,
        edge_key: key,
        waypoints,
        spans,
        markers,
    })
}
