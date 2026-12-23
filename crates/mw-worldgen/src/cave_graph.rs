//! 3×3 邻域确定性洞穴主干连通图与对称桥边契约。
//!
//! 全部散列与噪声显式绑定 `version = 2`（salt `0xE10..=0xE19`），纯整数运算，
//! 通过 `(dist_sq, min(u, v), max(u, v))` 决断保证与区块加载顺序无关。

pub use crate::cave_corridor::{
    edges_for_aabb, is_minor_tunnel, minor_tunnel_open, point_in_corridor, sample_edge_points,
    slope_ok, MINOR_A_LAYER, MINOR_B_LAYER, WARP_LAYER,
};
use crate::cave_mask::CaveKind;
use crate::hash::{below, hash2_versioned, hash3_versioned};

const GRAPH_VERSION: u32 = 2;

/// 网元边长（256×256）。
pub const REGION: i64 = 256;
/// 网元内节点距边界最小留白。
pub const NODE_MARGIN: i64 = 24;
/// 跨区块边 AABB 外扩裕量：管半径最大 5 + 扭曲 3 + 裕量。
pub const EDGE_PAD: i64 = 12;
/// 限流次级毛细隧道判定阈值。
pub const MINOR_WIDTH: i64 = 8;

/// 节点数（`2..=4`）盐值。
pub const SALT_GRAPH_COUNT: u32 = 0xE10;
/// 节点 X 坐标盐值。
pub const SALT_GRAPH_X: u32 = 0xE11;
/// 节点 Y 坐标盐值。
pub const SALT_GRAPH_Y: u32 = 0xE12;
/// 节点 Z 坐标盐值。
pub const SALT_GRAPH_Z: u32 = 0xE13;
/// 节点映射原型（A1–A9）盐值。
pub const SALT_GRAPH_KIND: u32 = 0xE14;
/// 对角环边门控（25%）盐值。
pub const SALT_GRAPH_LOOP_GATE: u32 = 0xE15;
/// 二次贝塞尔中控点偏移盐值。
pub const SALT_GRAPH_CTRL: u32 = 0xE16;
/// 主廊管壁扭曲盐值。
pub const SALT_GRAPH_WARP: u32 = 0xE17;
/// 限流次级毛细隧道噪声 A 盐值。
pub const SALT_GRAPH_MINOR_A: u32 = 0xE18;
/// 限流次级毛细隧道噪声 B 盐值。
pub const SALT_GRAPH_MINOR_B: u32 = 0xE19;

const NODE_KINDS: [CaveKind; 10] = [
    CaveKind::A1Sinkhole,
    CaveKind::A2Travertine,
    CaveKind::A3CollapseDome,
    CaveKind::A4FaultRift,
    CaveKind::A5FungalVault,
    CaveKind::A6BasaltTube,
    CaveKind::A7Aquifer,
    CaveKind::A8Geode,
    CaveKind::A8Halite,
    CaveKind::A9Geothermal,
];

/// 网元内洞厅节点的全局规范化标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CaveNodeId {
    /// 网元 X 编号。
    pub rx: i64,
    /// 网元 Z 编号。
    pub rz: i64,
    /// 网元内局部索引（`0..=3`）。
    pub local: u8,
}

/// 洞穴主干连通图节点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaveNode {
    /// 节点全局标识。
    pub id: CaveNodeId,
    /// 节点世界 X 坐标。
    pub x: i64,
    /// 节点世界 Y 坐标。
    pub y: i64,
    /// 节点世界 Z 坐标。
    pub z: i64,
    /// 节点映射的洞厅原型（A1–A9）。
    pub kind: CaveKind,
    /// 洞厅基准半径。
    pub radius: i64,
}

/// 规范化主干廊道边（恒满足 `a < b`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaveEdge {
    /// 较小端点标识。
    pub a: CaveNodeId,
    /// 较大端点标识。
    pub b: CaveNodeId,
    /// 二次贝塞尔中控点坐标 `[x, y, z]`。
    pub ctrl: [i64; 3],
    /// 廊道净宽（`4..=6`）。
    pub width: i64,
    /// 廊道净高（`4..=6`）。
    pub height: i64,
}

/// 附带完整端点坐标的已解析主干边。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedEdge {
    /// 规范化主干边。
    pub edge: CaveEdge,
    /// 对应 `edge.a` 的节点。
    pub from: CaveNode,
    /// 对应 `edge.b` 的节点。
    pub to: CaveNode,
}

/// 边权距离平方：`dx*dx + dz*dz + 2*dy*dy`。
pub const fn edge_dist_sq(a: &CaveNode, b: &CaveNode) -> i64 {
    let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
    dx * dx + dz * dz + 2 * dy * dy
}

fn edge_key(a: &CaveNode, b: &CaveNode) -> (i64, CaveNodeId, CaveNodeId) {
    let (u, v) = if a.id < b.id {
        (a.id, b.id)
    } else {
        (b.id, a.id)
    };
    (edge_dist_sq(a, b), u, v)
}

fn build_resolved(seed: i64, a: CaveNode, b: CaveNode) -> ResolvedEdge {
    let (from, to) = if a.id < b.id { (a, b) } else { (b, a) };
    let (u, v) = (from.id, to.id);
    let ha = hash3_versioned(
        GRAPH_VERSION,
        seed,
        SALT_GRAPH_CTRL,
        u.rx,
        u.local as i64,
        u.rz,
    );
    let hb = hash3_versioned(
        GRAPH_VERSION,
        seed,
        SALT_GRAPH_CTRL,
        v.rx,
        v.local as i64,
        v.rz,
    );
    let h = hash2_versioned(GRAPH_VERSION, seed, SALT_GRAPH_CTRL, ha as i64, hb as i64);
    let ctrl = [
        (from.x + to.x) / 2 + below(h, 21) as i64 - 10,
        ((from.y + to.y) / 2 + below(h.rotate_left(16), 9) as i64 - 4).clamp(6, 52),
        (from.z + to.z) / 2 + below(h.rotate_left(32), 21) as i64 - 10,
    ];
    let width = 4 + below(h.rotate_left(48), 3) as i64;
    let height = 4 + below(h.rotate_left(52), 3) as i64;
    let edge = CaveEdge {
        a: u,
        b: v,
        ctrl,
        width,
        height,
    };
    ResolvedEdge { edge, from, to }
}

/// 生成网元 `R(rx, rz)` 内的 `2..=4` 个主干节点。
pub fn region_nodes(seed: i64, rx: i64, rz: i64) -> Vec<CaveNode> {
    let count = 2 + below(
        hash2_versioned(GRAPH_VERSION, seed, SALT_GRAPH_COUNT, rx, rz),
        3,
    ) as u8;
    let span = (REGION - 2 * NODE_MARGIN) as u64;
    (0..count)
        .map(|local| {
            let l = local as i64;
            let h = |salt| hash3_versioned(GRAPH_VERSION, seed, salt, rx, l, rz);
            let hk = h(SALT_GRAPH_KIND);
            CaveNode {
                id: CaveNodeId { rx, rz, local },
                x: rx * REGION + NODE_MARGIN + below(h(SALT_GRAPH_X), span) as i64,
                y: 10 + below(h(SALT_GRAPH_Y), 37) as i64,
                z: rz * REGION + NODE_MARGIN + below(h(SALT_GRAPH_Z), span) as i64,
                kind: NODE_KINDS[below(hk, NODE_KINDS.len() as u64) as usize],
                radius: 6 + below(hk.rotate_left(17), 7) as i64,
            }
        })
        .collect()
}

/// 对角网元环边对称门控（约 25% 开启）。
pub fn diagonal_loop_open(seed: i64, r1: (i64, i64), r2: (i64, i64)) -> bool {
    let (a, b) = if r1 < r2 { (r1, r2) } else { (r2, r1) };
    let ha = hash2_versioned(GRAPH_VERSION, seed, SALT_GRAPH_LOOP_GATE, a.0, a.1) as i64;
    let hb = hash2_versioned(GRAPH_VERSION, seed, SALT_GRAPH_LOOP_GATE, b.0, b.1) as i64;
    below(
        hash2_versioned(GRAPH_VERSION, seed, SALT_GRAPH_LOOP_GATE, ha, hb),
        100,
    ) < 25
}

fn uf_find(p: &mut [usize; 4], mut x: usize) -> usize {
    while p[x] != x {
        p[x] = p[p[x]];
        x = p[x];
    }
    x
}

/// 使用 Kruskal 算法生成网元内最小生成树边集。
pub fn region_mst_edges(seed: i64, rx: i64, rz: i64) -> Vec<ResolvedEdge> {
    let nodes = region_nodes(seed, rx, rz);
    let ns = nodes.as_slice();
    let mut pairs: Vec<_> = (0..ns.len())
        .flat_map(|i| ((i + 1)..ns.len()).map(move |j| (edge_key(&ns[i], &ns[j]), i, j)))
        .collect();
    pairs.sort_by_key(|p| p.0);
    let (mut parent, mut out) = ([0, 1, 2, 3], Vec::with_capacity(nodes.len() - 1));
    for (_, i, j) in pairs {
        let (ri, rj) = (uf_find(&mut parent, i), uf_find(&mut parent, j));
        if ri != rj {
            parent[ri] = rj;
            out.push(build_resolved(seed, nodes[i], nodes[j]));
        }
    }
    out.sort_by_key(|e| (e.edge.a, e.edge.b));
    out
}

/// 生成两相邻网元间的唯一对称桥边（正交必连，对角按 25% 门控）。
pub fn bridge_edge(seed: i64, r1: (i64, i64), r2: (i64, i64)) -> Option<ResolvedEdge> {
    let (dx, dz) = ((r1.0 - r2.0).abs(), (r1.1 - r2.1).abs());
    if dx + dz != 1 && !(dx == 1 && dz == 1 && diagonal_loop_open(seed, r1, r2)) {
        return None;
    }
    let (na, nb) = (
        region_nodes(seed, r1.0, r1.1),
        region_nodes(seed, r2.0, r2.1),
    );
    na.iter()
        .flat_map(|&a| nb.iter().map(move |&b| (edge_key(&a, &b), a, b)))
        .min_by_key(|t| t.0)
        .map(|(_, a, b)| build_resolved(seed, a, b))
}

/// 枚举单个网元 3×3 邻域内的全部规范化主干边（已排序去重）。
pub fn neighborhood_edges(seed: i64, crx: i64, crz: i64) -> Vec<ResolvedEdge> {
    let rs: Vec<_> = (-1..=1)
        .flat_map(|dz| (-1..=1).map(move |dx| (crx + dx, crz + dz)))
        .collect();
    let mut out: Vec<_> = rs
        .iter()
        .flat_map(|&(rx, rz)| region_mst_edges(seed, rx, rz))
        .collect();
    for i in 0..rs.len() {
        for j in (i + 1)..rs.len() {
            out.extend(bridge_edge(seed, rs[i], rs[j]));
        }
    }
    out.sort_by_key(|e| (e.edge.a, e.edge.b));
    out.dedup_by_key(|e| (e.edge.a, e.edge.b));
    out
}

/// 收集给定网元列表（任意顺序）涉及的去重规范化 [`CaveEdge`] 集合。
pub fn collect_edges_for_regions(seed: i64, regions: &[(i64, i64)]) -> Vec<CaveEdge> {
    let mut out: Vec<_> = regions
        .iter()
        .flat_map(|&(rx, rz)| neighborhood_edges(seed, rx, rz).into_iter().map(|r| r.edge))
        .collect();
    out.sort_by_key(|e| (e.a, e.b));
    out.dedup_by_key(|e| (e.a, e.b));
    out
}
