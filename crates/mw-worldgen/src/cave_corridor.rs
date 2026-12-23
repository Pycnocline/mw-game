//! 主干廊道折线采样、纵坡水平折点插入、平底拱顶截面与限流次级毛细隧道判定。
//!
//! 从 [`crate::cave_graph`] 拆出以保持单文件不超过 300 行；对外统一由 `cave_graph` 重导出。

use crate::cave_graph::{
    neighborhood_edges, CaveEdge, ResolvedEdge, EDGE_PAD, MINOR_WIDTH, REGION, SALT_GRAPH_MINOR_A,
    SALT_GRAPH_MINOR_B, SALT_GRAPH_WARP,
};
use crate::cave_zones::CaveZone;
use crate::lattice::Layer;

const GRAPH_VERSION: u32 = 2;

/// 主廊管壁扭曲噪声层（`version = 2`，振幅 3）。
pub const WARP_LAYER: Layer = Layer::new_versioned(GRAPH_VERSION, SALT_GRAPH_WARP, 16, 3);
/// 次级毛细隧道噪声 A 层（`version = 2`）。
pub const MINOR_A_LAYER: Layer = Layer::new_versioned(GRAPH_VERSION, SALT_GRAPH_MINOR_A, 24, 100);
/// 次级毛细隧道噪声 B 层（`version = 2`）。
pub const MINOR_B_LAYER: Layer = Layer::new_versioned(GRAPH_VERSION, SALT_GRAPH_MINOR_B, 24, 100);

/// 判定相邻折线点间的纵坡是否满足 `|dy| / dxz <= 0.6`。
pub const fn slope_ok(p: [i64; 3], q: [i64; 3]) -> bool {
    let (dx, dy, dz) = (q[0] - p[0], q[1] - p[1], q[2] - p[2]);
    25 * dy * dy <= 9 * (dx * dx + dz * dz)
}

fn sample_leg(p: [i64; 3], q: [i64; 3]) -> Vec<[i64; 3]> {
    for segs in (1..=8_i64).rev() {
        let pts: Vec<[i64; 3]> = (0..=segs)
            .map(|i| std::array::from_fn(|k| p[k] + (q[k] - p[k]) * i / segs))
            .collect();
        if pts.windows(2).all(|w| slope_ok(w[0], w[1])) {
            return pts;
        }
    }
    vec![p, q]
}

/// 采样主干廊道中心折线（贝塞尔 `t ∈ 0..=16`，纵坡 `> 0.6` 时自动插入中间水平折点）。
pub fn sample_edge_points(r: &ResolvedEdge) -> Vec<[i64; 3]> {
    let (a, c, b) = (r.from, r.edge.ctrl, r.to);
    let bez: Vec<[i64; 3]> = (0..=16_i64)
        .map(|t| {
            let u = 16 - t;
            let f = |p, m, q| (u * u * p + 2 * u * t * m + t * t * q) / 256;
            [f(a.x, c[0], b.x), f(a.y, c[1], b.y), f(a.z, c[2], b.z)]
        })
        .collect();
    if bez.windows(2).all(|w| slope_ok(w[0], w[1])) {
        return bez;
    }
    let mid_y = (a.y + b.y) / 2;
    let need = ((5 * (mid_y - a.y).abs() + 2) / 3).max((5 * (b.y - mid_y).abs() + 2) / 3) + 4;
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let chord2 = dx * dx + dz * dz;
    let (px, pz, plen) = if chord2 == 0 {
        (1, 0, 1)
    } else {
        (-dz, dx, (chord2 as u64).isqrt() as i64)
    };
    let h = if need * need > chord2 / 4 {
        ((need * need - chord2 / 4) as u64).isqrt() as i64 + 2
    } else {
        2
    };
    let land = [
        (a.x + b.x) / 2 + px * h / plen.max(1),
        mid_y,
        (a.z + b.z) / 2 + pz * h / plen.max(1),
    ];
    let mut out = sample_leg([a.x, a.y, a.z], land);
    out.extend(sample_leg(land, [b.x, b.y, b.z]).into_iter().skip(1));
    out
}

/// 查询与包围盒 `[x0..=x1, y0..=y1, z0..=z1]` 相交的 3×3 邻域主干边及其折线点。
pub fn edges_for_aabb(
    seed: i64,
    x0: i64,
    y0: i64,
    z0: i64,
    x1: i64,
    y1: i64,
    z1: i64,
) -> Vec<(ResolvedEdge, Vec<[i64; 3]>)> {
    let cx = ((x0 + x1) / 2).div_euclid(REGION);
    let cz = ((z0 + z1) / 2).div_euclid(REGION);
    let (lo, hi) = ([x0, y0, z0], [x1, y1, z1]);
    neighborhood_edges(seed, cx, cz)
        .into_iter()
        .filter_map(|r| {
            let pts = sample_edge_points(&r);
            let hit = (0..3).all(|k| {
                let min_v = pts.iter().map(|p| p[k]).min().unwrap_or(0);
                let max_v = pts.iter().map(|p| p[k]).max().unwrap_or(0);
                max_v + EDGE_PAD >= lo[k] && min_v - EDGE_PAD <= hi[k]
            });
            hit.then_some((r, pts))
        })
        .collect()
}

/// 判定体素是否位于主干廊道平底拱顶截面内（底切 `dy >= -1`，净宽/净高 `>= 4`）。
pub fn point_in_corridor(
    edge: &CaveEdge,
    pts: &[[i64; 3]],
    x: i64,
    y: i64,
    z: i64,
    warp: i64,
) -> bool {
    let base_r = (edge.width + 1) / 2;
    let eff_r = (base_r + warp.max(0)).clamp(base_r, 5);
    let top_dy = edge.height - 2;
    pts.windows(2).any(|w| {
        let (p, q) = (w[0], w[1]);
        let (abx, aby, abz) = (q[0] - p[0], q[1] - p[1], q[2] - p[2]);
        let len2_xz = abx * abx + abz * abz;
        let len2 = len2_xz + aby * aby;
        let t = if len2_xz > 0 {
            (((x - p[0]) * abx + (z - p[2]) * abz) * 256 / len2_xz).clamp(0, 256)
        } else if len2 > 0 {
            (((x - p[0]) * abx + (y - p[1]) * aby + (z - p[2]) * abz) * 256 / len2).clamp(0, 256)
        } else {
            0
        };
        let dy = y - (p[1] + (aby * t + 128) / 256);
        if dy < -1 || dy > top_dy {
            return false;
        }
        let r = if dy == top_dy {
            (eff_r - 1).max(1)
        } else {
            eff_r
        };
        let (dx, dz) = (
            x * 256 - (p[0] * 256 + abx * t),
            z * 256 - (p[2] * 256 + abz * t),
        );
        dx * dx + dz * dz <= (r * 256) * (r * 256)
    })
}

/// 判定给定双噪声值是否命中限流次级毛细隧道（`width = 8`，`zone != Deep || y >= 10`）。
pub const fn minor_tunnel_open(y: i64, zone: CaveZone, a: i64, b: i64) -> bool {
    y >= 2
        && (!matches!(zone, CaveZone::Deep) || y >= 10)
        && a.abs() < MINOR_WIDTH
        && b.abs() < MINOR_WIDTH
}

/// 按纯函数采样指定坐标是否位于限流次级毛细隧道内。
pub fn is_minor_tunnel(seed: i64, zone: CaveZone, x: i64, y: i64, z: i64) -> bool {
    if y < 2 || (matches!(zone, CaveZone::Deep) && y < 10) {
        return false;
    }
    minor_tunnel_open(
        y,
        zone,
        MINOR_A_LAYER.sample3(seed, x, y, z),
        MINOR_B_LAYER.sample3(seed, x, y, z),
    )
}
