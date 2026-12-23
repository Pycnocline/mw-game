//! 槽位 `5c`（A8）：双子封闭穹室（向心晶簇晶洞与阶梯层纹盐丘穹顶）。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xEC0..=0xEC4`），纯整数运算。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_graph::{region_nodes, CaveNode, REGION};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::cave_pipeline::can_carve_at;
use crate::cave_zones::ZoneParams;
use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned, hash3_versioned};
use crate::portals::NoPortals;
use crate::v2_dispatch::CaveBlocksV2;

const VER: u32 = 2;
#[rustfmt::skip]
const DIRS26: [[i64; 3]; 26] = [
    [-577,-577,-577],[0,-707,-707],[577,-577,-577],[-707,-707,0],[0,-1000,0],[707,-707,0],
    [-577,-577,577],[0,-707,707],[577,-577,577],[-707,0,-707],[0,0,-1000],[707,0,-707],
    [-1000,0,0],[1000,0,0],[-707,0,707],[0,0,1000],[707,0,707],[-577,577,-577],[0,707,-707],
    [577,577,-577],[-707,707,0],[0,1000,0],[707,707,0],[-577,577,577],[0,707,707],[577,577,577],
];

/// A8 晶洞与盐丘变体选择盐值。
pub const SALT_A8_VARIANT: u32 = 0xEC0;
/// A8 穹室半径参数盐值。
pub const SALT_A8_RADIUS: u32 = 0xEC1;
/// A8 晶簇向心方向盐值。
pub const SALT_A8_CRYSTAL_DIR: u32 = 0xEC2;
/// A8 晶簇长度盐值（`2..=5`）。
pub const SALT_A8_CRYSTAL_LEN: u32 = 0xEC3;
/// A8 盐丘水平蒸发岩层纹扭曲盐值。
pub const SALT_A8_SALT_BAND: u32 = 0xEC4;

/// A8 双子穹室形态枚举。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GeodeKind {
    /// 双层封闭壳晶洞（内半径 `(r_in, ry_in)`、可选入口方向、向心晶簇 `(dir×1000, len)`）。
    Geode {
        /// 内壳水平与垂直半径。
        inner: (i64, i64),
        /// 可选水平入口方向 `(dx, dz)`。
        door: Option<(i64, i64)>,
        /// 向心晶簇列表。
        crystals: Vec<([i64; 3], i64)>,
    },
    /// 强构造域阶梯蒸发岩盐丘穹顶。
    SaltDome {
        /// 半轴 `(rx, ry, rz)`。
        radii: (i64, i64, i64),
    },
}

/// A8 完整施工参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeodeChamber {
    /// 穹室锚点 `(cx, cy, cz)`（盐丘中 `cy` 为 `y_floor`）。
    pub center: (i64, i64, i64),
    /// 晶洞或盐丘变体。
    pub kind: GeodeKind,
}

impl GeodeChamber {
    /// 判定影响盒是否与指定 AABB 相交。
    pub fn in_aabb(&self, lo: (i64, i64, i64), hi: (i64, i64, i64)) -> bool {
        let (cx, cy, cz) = self.center;
        let (px, py0, py1, pz) = match self.kind {
            GeodeKind::Geode { inner: (r, ry), .. } => (r + 3, cy - ry - 3, cy + ry + 3, r + 3),
            GeodeKind::SaltDome {
                radii: (rx, ry, rz),
            } => (rx + 3, cy - 2, cy + ry + 3, rz + 3),
        };
        hi.0 >= cx - px
            && lo.0 <= cx + px
            && hi.2 >= cz - pz
            && lo.2 <= cz + pz
            && hi.1 >= py0
            && lo.1 <= py1
    }

    const fn in_ellip(dx: i64, dy: i64, dz: i64, r: i64, ry: i64) -> bool {
        (dx * dx + dz * dz) * ry * ry + dy * dy * r * r <= r * r * ry * ry
    }
}

/// 若节点为 `A8Geode` 或 `A8Halite`，构造其确定性晶洞或盐丘参数。
pub fn geode_for_node(seed: i64, node: &CaveNode) -> Option<GeodeChamber> {
    if !matches!(node.kind, CaveKind::A8Geode | CaveKind::A8Halite) {
        return None;
    }
    let id = (node.id.rx, node.id.local as i64, node.id.rz);
    let h = |s| hash3_versioned(VER, seed, s, id.0, id.1, id.2);
    let (hv, hr) = (h(SALT_A8_VARIANT), h(SALT_A8_RADIUS));
    if ZoneParams::sample(seed, node.x, node.z).tectonic >= 40 && below(hv, 100) < 70 {
        let radii = (
            14 + below(hr, 11) as i64,
            12 + below(hr.rotate_left(12), 9) as i64,
            14 + below(hr.rotate_left(24), 11) as i64,
        );
        let kind = GeodeKind::SaltDome { radii };
        return Some(GeodeChamber {
            center: (node.x, node.y.clamp(4, 42), node.z),
            kind,
        });
    }
    let (r, ry) = (8 + below(hr, 7) as i64, 6 + below(hr, 7) as i64);
    let card = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let door =
        (below(hv.rotate_left(16), 2) == 0).then(|| card[below(hv.rotate_left(24), 4) as usize]);
    let (hd, hl) = (h(SALT_A8_CRYSTAL_DIR), h(SALT_A8_CRYSTAL_LEN));
    let crystals = (0..(8 + below(hd, 9) as usize))
        .map(|i| {
            let di = below(hd.rotate_left((i * 7 + 5) as u32), 26) as usize;
            (
                DIRS26[di],
                2 + below(hl.rotate_left((i * 5) as u32), 4) as i64,
            )
        })
        .collect();
    let kind = GeodeKind::Geode {
        inner: (r, ry),
        door,
        crystals,
    };
    Some(GeodeChamber {
        center: (node.x, node.y.max(ry + 5), node.z),
        kind,
    })
}

fn crystal_pts(
    c: (i64, i64, i64),
    (r, ry): (i64, i64),
    cs: &[([i64; 3], i64)],
) -> Vec<(i64, i64, i64)> {
    let mut out = Vec::new();
    for &(d, len) in cs {
        let sc = |w: i64| (d[0] * w / 1000, d[1] * w / 1000, d[2] * w / 1000);
        let wall = (1..=r + 1)
            .find(|&w| {
                let (dx, dy, dz) = sc(w);
                !GeodeChamber::in_ellip(dx, dy, dz, r, ry)
            })
            .unwrap_or(r + 1);
        for step in 0..len {
            let (dx, dy, dz) = sc((wall - 1).max(0) - step);
            if dx * dx + dy * dy + dz * dz < 16 {
                break;
            }
            out.push((c.0 + dx, c.1 + dy, c.2 + dz));
        }
    }
    out
}

fn apply_geode(
    ctx: &GenCtx,
    g: &GeodeChamber,
    bl: &CaveBlocksV2,
    mask: &mut CaveMask,
    chunk: &mut dyn ChunkAccess,
) {
    let ((ox, oy, oz), p, (cx, cy, cz)) = (chunk.origin(), ctx.palette, g.center);
    let GeodeKind::Geode {
        inner: (r, ry),
        door,
        ref crystals,
    } = g.kind
    else {
        return;
    };
    let pts = crystal_pts(g.center, (r, ry), crystals);
    let (rind, crys) = (bl.geode_rind_or(p), bl.crystal_cluster_or(p));
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let surf = ctx.height.surface(ctx.seed, x, z);
            let (dx, dz, lx, lz) = (x - cx, z - cz, (x - ox) as usize, (z - oz) as usize);
            for y in oy.max(2)..=(oy + SIZE - 1).min(surf - 4) {
                let (dy, ly) = (y - cy, (y - oy) as usize);
                if !GeodeChamber::in_ellip(dx, dy, dz, r + 2, ry + 2) {
                    continue;
                }
                let is_door = door.is_some_and(|(ux, uz)| {
                    dx * ux + dz * uz > 0 && (dx * -uz + dz * ux).abs() <= 1 && dy.abs() <= 1
                });
                if GeodeChamber::in_ellip(dx, dy, dz, r, ry) {
                    if !mask.is_protected(lx, ly, lz) {
                        mask.set_kind_if_higher(lx, ly, lz, CaveKind::A8Geode);
                        if mask.kind(lx, ly, lz) == CaveKind::A8Geode {
                            let b = if pts.contains(&(x, y, z)) {
                                crys
                            } else {
                                p.air
                            };
                            chunk.set(x, y, z, b);
                        }
                    }
                } else if is_door {
                    mask.set_kind_if_higher(lx, ly, lz, CaveKind::A8Geode);
                    chunk.set(x, y, z, p.air);
                } else {
                    chunk.set(x, y, z, rind);
                    mask.set_kind(lx, ly, lz, CaveKind::Solid);
                    mask.add_flags(lx, ly, lz, CaveMask::FLAG_LINED);
                }
            }
        }
    }
}

fn apply_salt(
    ctx: &GenCtx,
    g: &GeodeChamber,
    bl: &CaveBlocksV2,
    mask: &mut CaveMask,
    chunk: &mut dyn ChunkAccess,
) {
    let ((ox, oy, oz), p, (cx, fy, cz)) = (chunk.origin(), ctx.palette, g.center);
    let GeodeKind::SaltDome {
        radii: (rx, ry, rz),
    } = g.kind
    else {
        return;
    };
    let (halite, lime, pool_r) = (bl.halite_or(p), p.decor.limestone, rx.min(rz) / 3);
    let (pr2, pr1_2) = (pool_r * pool_r, (pool_r + 1) * (pool_r + 1));
    let ell = |dx: i64, qy: i64, dz: i64, a: i64, b: i64, c: i64| {
        dx * dx * b * b * c * c + dz * dz * a * a * c * c + qy * qy * a * a * b * b
            <= a * a * b * b * c * c
    };
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let (surf, dx, dz) = (ctx.height.surface(ctx.seed, x, z), x - cx, z - cz);
            let d2 = dx * dx + dz * dz;
            let warp = below(hash2_versioned(VER, ctx.seed, SALT_A8_SALT_BAND, x, z), 3) as i64;
            let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
            for y in oy.max(2)..=(oy + SIZE - 1).min(surf - 4) {
                let ly = (y - oy) as usize;
                if y == fy - 1 && d2 <= pr2 {
                    chunk.set(x, y, z, p.water);
                    mask.set_kind_if_higher(lx, ly, lz, CaveKind::A8Halite);
                    mask.add_flags(lx, ly, lz, CaveMask::FLAG_FLOODED);
                } else if (y == fy - 2 && d2 <= pr2) || (y == fy - 1 && d2 > pr2 && d2 <= pr1_2) {
                    chunk.set(x, y, z, lime);
                    mask.set_kind(lx, ly, lz, CaveKind::Solid);
                    mask.add_flags(lx, ly, lz, CaveMask::FLAG_LINED);
                } else if y >= fy && can_carve_at(ctx, &NoPortals, x, y, z, surf) {
                    let qy = (y - fy) / 5 * 5;
                    let cur = chunk.get(x, y, z);
                    if ell(dx, qy, dz, rx, ry, rz) && !mask.is_protected(lx, ly, lz) {
                        mask.set_kind_if_higher(lx, ly, lz, CaveKind::A8Halite);
                        let ok = cur.is_some_and(|b| b == p.air || p.is_rock(b));
                        if mask.kind(lx, ly, lz) == CaveKind::A8Halite && ok {
                            chunk.set(x, y, z, p.air);
                        }
                    } else if ell(dx, qy, dz, rx + 2, ry + 2, rz + 2)
                        && cur.is_some_and(|b| p.is_rock(b))
                    {
                        let mat = if (y + warp).rem_euclid(5) <= 2 {
                            halite
                        } else {
                            lime
                        };
                        chunk.set(x, y, z, mat);
                    }
                }
            }
        }
    }
}

/// 在单个区块上应用 3×3 邻域内命中的全部 A8 晶洞与盐丘实例。
pub fn apply_a8(ctx: &GenCtx, bl: &CaveBlocksV2, mask: &mut CaveMask, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    let (lo, hi) = ((ox, oy, oz), (ox + SIZE - 1, oy + SIZE - 1, oz + SIZE - 1));
    let (cx, cz) = ((ox + 8).div_euclid(REGION), (oz + 8).div_euclid(REGION));
    for rz in cz - 1..=cz + 1 {
        for rx in cx - 1..=cx + 1 {
            for node in region_nodes(ctx.seed, rx, rz) {
                if let Some(g) = geode_for_node(ctx.seed, &node).filter(|g| g.in_aabb(lo, hi)) {
                    match g.kind {
                        GeodeKind::Geode { .. } => apply_geode(ctx, &g, bl, mask, chunk),
                        GeodeKind::SaltDome { .. } => apply_salt(ctx, &g, bl, mask, chunk),
                    }
                }
            }
        }
    }
}
