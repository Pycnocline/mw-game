//! 槽位 `5a`：A6 玄武岩六棱柱廊与排空熔岩管道子阶段（含 `lava_v2` 局域熔岩填充）。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xE88..=0xE8C`），纯整数运算。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_graph::{region_nodes, CaveNode, REGION};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::cave_pipeline::can_carve_at;
use crate::cave_zones::ZoneParams;
use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned, hash3_versioned};
use crate::lava_v2::{fill_local_lava, LavaV2Config};
use crate::palette::BlockId;
use crate::portals::NoPortals;
use crate::v2_dispatch::{CaveBlocksV2, CavePass};

const VER: u32 = 2;
const HEX: i64 = 4;
const LOCKED: u8 = CaveMask::FLAG_FLOODED | CaveMask::FLAG_LINED | CaveMask::FLAG_PROTECT;
#[rustfmt::skip]
const DIRS16: [(i64, i64); 16] = [
    (1000, 0), (924, 383), (707, 707), (383, 924),
    (0, 1000), (-383, 924), (-707, 707), (-924, 383),
    (-1000, 0), (-924, -383), (-707, -707), (-383, -924),
    (0, -1000), (383, -924), (707, -707), (924, -383),
];

/// A6 导管主轴与尺寸盐值。
pub const SALT_A6_AXIS: u32 = 0xE88;
/// A6 六棱柱底台与顶垂高度盐值。
pub const SALT_A6_COL_HEIGHT: u32 = 0xE89;
/// A6 六棱柱端面微抖动盐值。
pub const SALT_A6_COL_JITTER: u32 = 0xE8A;
/// A6 中央熔岩沟槽调制盐值。
pub const SALT_A6_TROUGH: u32 = 0xE8B;
/// A6 侧壁古熔岩液位岩棱盐值。
pub const SALT_A6_LEDGE: u32 = 0xE8C;

/// A6 玄武岩六棱柱廊圆拱导管参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BasaltTube {
    /// 节点局部索引（用于柱高散列）。
    pub local: i64,
    /// 中心世界坐标与底面高度 `(cx, floor_y, cz)`。
    pub center: (i64, i64, i64),
    /// 定点单位方向 `(ux, uz)`（×1000）。
    pub dir: (i64, i64),
    /// 导管 `(长度 48..=96, 半宽 6..=12, 拱高 8..=13, 沟槽下凹)`。
    pub dims: (i64, i64, i64, i64),
}

impl BasaltTube {
    /// 计算世界坐标在导管轴向与横向上的定点投影 `(s, perp)`。
    pub const fn project(&self, x: i64, z: i64) -> (i64, i64) {
        let (dx, dz) = (x - self.center.0, z - self.center.2);
        let (ux, uz) = self.dir;
        (
            (dx * ux + dz * uz).div_euclid(1000),
            (dx * -uz + dz * ux).div_euclid(1000),
        )
    }

    /// 判定 `(perp, y)` 是否位于圆拱腔体截面内。
    pub const fn in_arch(&self, perp: i64, y: i64) -> bool {
        let (dy, hw, h) = (y - self.center.1, self.dims.1, self.dims.2);
        dy >= 0 && perp.abs() <= hw && dy * dy * hw * hw + perp * perp * h * h <= h * h * hw * hw
    }

    /// 判定导管影响盒是否与指定 AABB 相交。
    pub const fn in_aabb(&self, lo: (i64, i64, i64), hi: (i64, i64, i64)) -> bool {
        let (pad, (cx, fy, cz), (_, _, h, rec)) =
            (self.dims.0 / 2 + self.dims.1 + 4, self.center, self.dims);
        hi.0 >= cx - pad
            && lo.0 <= cx + pad
            && hi.2 >= cz - pad
            && lo.2 <= cz + pad
            && hi.1 >= fy - rec - 3
            && lo.1 <= fy + h + 2
    }

    /// 判定世界坐标 `(x, z)` 是否命中六棱晶格柱截面，并返回 `(in_col, col, row)`。
    pub const fn hex_cell(x: i64, z: i64) -> (bool, i64, i64) {
        let row = z.div_euclid(HEX);
        let odd = row & 1 == 1;
        let col = if odd { x + HEX / 2 } else { x }.div_euclid(HEX);
        let cx = col * HEX + HEX / 2 - if odd { HEX / 2 } else { 0 };
        let (dx, dz) = ((x - cx).abs(), (z - (row * HEX + HEX / 2)).abs());
        let sum = (dx + dz * 2) / 2;
        (if dx > sum { dx } else { sum } <= 2, col, row)
    }

    /// 计算指定六棱柱 `(col, row)` 的 `(底台高 1..=5, 顶垂高 0..=3)`。
    pub fn column_heights(&self, seed: i64, col: i64, row: i64) -> (i64, i64) {
        let hh = hash3_versioned(VER, seed, SALT_A6_COL_HEIGHT, col, row, self.local);
        let hj = hash2_versioned(VER, seed, SALT_A6_COL_JITTER, col, row);
        let fh = (1 + below(hh, 5) as i64 + below(hj, 3) as i64 - 1).clamp(1, 5);
        let ch = (below(hh.rotate_left(16), 4) as i64 + below(hj.rotate_left(16), 3) as i64 - 1)
            .clamp(0, 3);
        (fh, ch)
    }

    fn trough_half(&self, seed: i64, s: i64) -> i64 {
        let h = hash2_versioned(VER, seed, SALT_A6_TROUGH, s.div_euclid(8), self.local);
        (self.dims.1 / 3 + below(h, 3) as i64 - 1).clamp(1, (self.dims.1 - 4).max(1))
    }
}

/// 若节点为高热域 `A6BasaltTube`，构造其确定性导管参数。
pub fn tube_for_node(seed: i64, node: &CaveNode, cfg: LavaV2Config) -> Option<BasaltTube> {
    if node.kind != CaveKind::A6BasaltTube
        || ZoneParams::sample(seed, node.x, node.z).heat < cfg.heat_threshold
    {
        return None;
    }
    let h = hash3_versioned(
        VER,
        seed,
        SALT_A6_AXIS,
        node.id.rx,
        node.id.local as i64,
        node.id.rz,
    );
    let rec = cfg.trough_recess.max(2);
    Some(BasaltTube {
        local: node.id.local as i64,
        center: (node.x, (node.y - 2).max(4 + rec), node.z),
        dir: DIRS16[below(h, DIRS16.len() as u64) as usize],
        dims: (
            48 + below(h.rotate_left(8), 49) as i64,
            6 + below(h.rotate_left(16), 7) as i64,
            8 + below(h.rotate_left(24), 6) as i64,
            rec,
        ),
    })
}

fn put(
    c: &mut dyn ChunkAccess,
    m: &mut CaveMask,
    (x, y, z): (i64, i64, i64),
    (lx, ly, lz): (usize, usize, usize),
    (b, f): (BlockId, u8),
) {
    if m.flags(lx, ly, lz) & LOCKED != 0 {
        return;
    }
    c.set(x, y, z, b);
    m.set_kind(lx, ly, lz, CaveKind::Solid);
    if f != 0 {
        m.add_flags(lx, ly, lz, f);
    }
}

fn apply_tube(
    ctx: &GenCtx,
    t: &BasaltTube,
    cfg: LavaV2Config,
    bl: &CaveBlocksV2,
    mask: &mut CaveMask,
    c: &mut dyn ChunkAccess,
) {
    let ((ox, oy, oz), p, col_mat) = (c.origin(), ctx.palette, bl.basalt_column_or(ctx.palette));
    let (fy, (len, hw, h, rec)) = (t.center.1, t.dims);
    let (y0, y1) = (oy.max(fy - rec - 3).max(2), (oy + SIZE - 1).min(fy + h + 1));
    let carve = |c: &mut dyn ChunkAccess,
                 m: &mut CaveMask,
                 w: (i64, i64, i64),
                 l: (usize, usize, usize)| {
        if m.flags(l.0, l.1, l.2) & LOCKED != 0 {
            return;
        }
        m.set_kind_if_higher(l.0, l.1, l.2, CaveKind::A6BasaltTube);
        let open = c
            .get(w.0, w.1, w.2)
            .is_some_and(|b| b == p.air || p.is_rock(b));
        if m.kind(l.0, l.1, l.2) == CaveKind::A6BasaltTube && open {
            c.set(w.0, w.1, w.2, p.air);
        }
    };
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let (s, perp) = t.project(x, z);
            let ap = perp.abs();
            if s.abs() > len / 2 || ap > hw {
                continue;
            }
            let (surf, tw) = (
                ctx.height.surface(ctx.seed, x, z),
                t.trough_half(ctx.seed, s),
            );
            let (in_col, col, row) = BasaltTube::hex_cell(x, z);
            let (fh, ch) = if in_col && ap >= tw + 4 {
                t.column_heights(ctx.seed, col, row)
            } else {
                (0, 0)
            };
            let hot = ZoneParams::sample(ctx.seed, x, z).heat >= cfg.heat_threshold;
            let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
            let tbot = fy - rec - 2;
            for y in y0..=y1 {
                if !can_carve_at(ctx, &NoPortals, x, y, z, surf) {
                    continue;
                }
                let (w, l) = ((x, y, z), (lx, (y - oy) as usize, lz));
                if y < fy {
                    if ap <= tw && y >= fy - rec {
                        carve(c, mask, w, l);
                    } else if ap <= tw && y >= tbot {
                        let skip = mask.flags(l.0, l.1, l.2) & LOCKED != 0
                            || mask.kind(l.0, l.1, l.2).priority()
                                > CaveKind::A6BasaltTube.priority();
                        if skip {
                            continue;
                        }
                        if hot {
                            c.set(x, y, z, p.lava.source);
                            mask.set_kind_if_higher(l.0, l.1, l.2, CaveKind::A6BasaltTube);
                            mask.add_flags(l.0, l.1, l.2, CaveMask::FLAG_LAVA);
                        } else {
                            c.set(x, y, z, p.lava.basalt);
                            mask.set_kind(l.0, l.1, l.2, CaveKind::Solid);
                            mask.add_flags(l.0, l.1, l.2, CaveMask::FLAG_LINED);
                        }
                    } else if (ap <= tw && y == tbot - 1) || ap == tw + 1 {
                        put(c, mask, w, l, (p.lava.basalt, CaveMask::FLAG_LINED));
                    } else if y == fy - 1 {
                        put(c, mask, w, l, (col_mat, 0));
                    }
                    continue;
                }
                if !t.in_arch(perp, y) {
                    continue;
                }
                let ledge = y == fy + 3
                    && perp != 0
                    && !t.in_arch(perp + perp.signum(), y)
                    && below(hash3_versioned(VER, ctx.seed, SALT_A6_LEDGE, x, y, z), 100) < 80;
                if ledge {
                    put(c, mask, w, l, (p.lava.basalt, CaveMask::FLAG_LINED));
                } else if y < fy + fh || (ch > 0 && !t.in_arch(perp, y + ch)) {
                    put(c, mask, w, l, (col_mat, 0));
                } else {
                    carve(c, mask, w, l);
                }
            }
        }
    }
}

/// 槽位 `5a` 子阶段：先雕刻 A6 玄武岩六棱柱廊，再执行 `lava_v2` 局域熔岩填充。
#[derive(Clone, Copy, Debug, Default)]
pub struct BasaltLavaPass {
    /// 局域熔岩配置。
    pub lava: LavaV2Config,
}

impl BasaltLavaPass {
    /// 以默认配置创建 `5a` 子阶段。
    pub const fn new() -> Self {
        Self {
            lava: LavaV2Config {
                heat_threshold: 55,
                basin_max_y: 8,
                trough_recess: 2,
            },
        }
    }
}

impl CavePass for BasaltLavaPass {
    fn name(&self) -> &'static str {
        "cave-basalt-5a"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        _: ZoneParams,
        bl: &CaveBlocksV2,
        mask: &mut CaveMask,
        c: &mut dyn ChunkAccess,
    ) {
        let (ox, oy, oz) = c.origin();
        let (lo, hi) = ((ox, oy, oz), (ox + SIZE - 1, oy + SIZE - 1, oz + SIZE - 1));
        let (cx, cz) = ((ox + 8).div_euclid(REGION), (oz + 8).div_euclid(REGION));
        for rz in cz - 1..=cz + 1 {
            for rx in cx - 1..=cx + 1 {
                for node in region_nodes(ctx.seed, rx, rz) {
                    if let Some(t) =
                        tube_for_node(ctx.seed, &node, self.lava).filter(|t| t.in_aabb(lo, hi))
                    {
                        apply_tube(ctx, &t, self.lava, bl, mask, c);
                    }
                }
            }
        }
        fill_local_lava(ctx, self.lava, mask, c);
    }
}
