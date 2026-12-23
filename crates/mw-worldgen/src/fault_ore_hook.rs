//! A4 断层裂谷平面几何与独立富矿壁强化阶段 [`FaultOreBoostStage`]。
//!
//! 全部散列与噪声显式绑定 `version = 2`（salt `0xE58..=0xE5C`），纯整数运算。
//! [`FaultOreBoostStage`] 紧随既有矿床阶段运行，不改 `ores.rs`，
//! 且绝不覆盖 `FLAG_PROTECT`、`FLAG_LINED` 与空气/水体格。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_graph::{region_nodes, CaveNode, REGION};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash3_versioned};
use crate::lattice::Layer;
use crate::palette::{BlockId, Palette};

const FAULT_VERSION: u32 = 2;

/// A4 断层门控盐值。
pub const SALT_A4_GATE: u32 = 0xE58;
/// A4 法向与倾角盐值。
pub const SALT_A4_NORMAL: u32 = 0xE59;
/// A4 错距盐值（`throw_y ∈ [4, 9]`）。
pub const SALT_A4_THROW: u32 = 0xE5A;
/// A4 平面距扭曲盐值（`[-2, 2]`）。
pub const SALT_A4_WARP: u32 = 0xE5B;
/// A4 富矿壁加权判定盐值（`8%–14%`）。
pub const SALT_A4_ORE_BOOST: u32 = 0xE5C;

/// A4 断层开挖与着色最小高度。
pub const A4_Y_MIN: i64 = 12;
/// A4 断层开挖与着色最大高度。
pub const A4_Y_MAX: i64 = 56;
/// A4 壁面错层着色外扩深度。
pub const A4_WALL_COLOR_DEPTH: i64 = 10;
/// A4 富矿壁强化外扩深度。
pub const A4_ORE_WALL_DEPTH: i64 = 2;

const A4_WARP_LAYER: Layer = Layer::new_versioned(FAULT_VERSION, SALT_A4_WARP, 24, 2);
const A4_GATE_PERCENT: u64 = 85;
const STRATA_PERIOD: i64 = 12;
const STRATA_BAND: i64 = 4;

/// A4 地下断层裂谷平面参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaultPlane {
    /// 断层锚点世界 X 坐标。
    pub px: i64,
    /// 断层锚点世界 Y 坐标。
    pub py: i64,
    /// 断层锚点世界 Z 坐标。
    pub pz: i64,
    /// 定点法向 X 分量（总长约 1000）。
    pub nx: i64,
    /// 定点法向 Y 分量（倾角 `60°–80°`，`|ny| ∈ [174, 500]`）。
    pub ny: i64,
    /// 定点法向 Z 分量（总长约 1000）。
    pub nz: i64,
    /// 沿走向半长（`40..=100`，全长 `80..=200`）。
    pub half_len: i64,
    /// 半宽（`3..=7`，全宽 `6..=14`）。
    pub half_w: i64,
    /// 垂向错距（`4..=9`）。
    pub throw_y: i64,
}

impl FaultPlane {
    /// 水平走向单位向量（定点 1000），与 `(nx, nz)` 正交。
    pub fn strike_dir(&self) -> (i64, i64) {
        let h = ((self.nx * self.nx + self.nz * self.nz).max(1) as u64).isqrt() as i64;
        (-self.nz * 1000 / h.max(1), self.nx * 1000 / h.max(1))
    }

    /// 沿走向的有符号投影距离 `t`。
    pub fn strike_t(&self, x: i64, z: i64) -> i64 {
        let (tx, tz) = self.strike_dir();
        ((x - self.px) * tx + (z - self.pz) * tz) / 1000
    }

    /// 含 `SALT_A4_WARP` 扭曲（`[-2, 2]`）的定点有符号平面距离 `d`。
    pub fn signed_distance(&self, seed: i64, x: i64, y: i64, z: i64) -> i64 {
        let dot = (x - self.px) * self.nx + (y - self.py) * self.ny + (z - self.pz) * self.nz;
        dot / 1000 + A4_WARP_LAYER.sample3(seed, x, y, z)
    }

    /// 计算壁面错层高度：`strata_y = y + sign(d) * (throw_y / 2)`。
    pub const fn strata_y(&self, y: i64, d: i64) -> i64 {
        y + if d >= 0 { 1 } else { -1 } * (self.throw_y / 2)
    }

    /// 返回该断层富矿壁的强化概率（`8..=14`%）。
    pub fn boost_percent(&self, seed: i64) -> u64 {
        let h = hash3_versioned(
            FAULT_VERSION,
            seed,
            SALT_A4_ORE_BOOST,
            self.px,
            self.py,
            self.pz,
        );
        8 + below(h, 7)
    }

    /// 判定断层及其壁面着色范围是否与给定世界包围盒相交。
    pub fn in_aabb(&self, x0: i64, y0: i64, z0: i64, x1: i64, y1: i64, z1: i64) -> bool {
        let r = self.half_len + self.half_w + A4_WALL_COLOR_DEPTH + 28;
        self.px + r >= x0
            && self.px - r <= x1
            && self.pz + r >= z0
            && self.pz - r <= z1
            && A4_Y_MAX >= y0
            && A4_Y_MIN <= y1
    }

    /// 判定体素是否位于裂谷开挖腔体内（`|d| < half_w`、`y ∈ [12, 56]`、`|t| <= half_len`）。
    pub fn contains_rift(&self, seed: i64, x: i64, y: i64, z: i64) -> bool {
        (A4_Y_MIN..=A4_Y_MAX).contains(&y)
            && self.strike_t(x, z).abs() <= self.half_len
            && self.signed_distance(seed, x, y, z).abs() < self.half_w
    }

    /// 按错层高度 `strata_y` 选取壁面岩层方块（周期 12，每层 4 格，错距 `4..=9` 不混叠）。
    pub fn strata_block(&self, p: &Palette, banded: BlockId, y: i64, d: i64) -> BlockId {
        match self.strata_y(y, d).rem_euclid(STRATA_PERIOD) {
            r if r < STRATA_BAND => p.decor.limestone,
            r if r < STRATA_BAND * 2 => banded,
            _ => p.decor.deep_stone,
        }
    }
}

/// 由指定 `A4FaultRift` 节点确定性生成断层平面（经 [`SALT_A4_GATE`] 门控）。
pub fn fault_for_node(seed: i64, node: &CaveNode) -> Option<FaultPlane> {
    if node.kind != CaveKind::A4FaultRift {
        return None;
    }
    let h3 = |s| hash3_versioned(FAULT_VERSION, seed, s, node.x, node.y, node.z);
    if below(h3(SALT_A4_GATE), 100) >= A4_GATE_PERCENT {
        return None;
    }
    let (hn, ht) = (h3(SALT_A4_NORMAL), h3(SALT_A4_THROW));
    let abs_ny = 174 + below(hn, 327) as i64;
    let ny = if (hn >> 16) & 1 == 0 { abs_ny } else { -abs_ny };
    let h_len = ((1_000_000_i64 - ny * ny) as u64).isqrt() as i64;
    let (ux, uz) = CIRCLE16[below(hn.rotate_left(23), 16) as usize];
    Some(FaultPlane {
        px: node.x,
        py: node.y.clamp(22, 46),
        pz: node.z,
        nx: ux * h_len / 1000,
        ny,
        nz: uz * h_len / 1000,
        half_len: 40 + below(ht, 61) as i64,
        half_w: 3 + below(ht.rotate_left(16), 5) as i64,
        throw_y: 4 + below(ht.rotate_left(32), 6) as i64,
    })
}

/// 枚举与世界包围盒相交的 3×3 邻域内全部活跃断层平面。
pub fn faults_in_aabb(
    seed: i64,
    x0: i64,
    y0: i64,
    z0: i64,
    x1: i64,
    y1: i64,
    z1: i64,
) -> Vec<FaultPlane> {
    if y1 < A4_Y_MIN || y0 > A4_Y_MAX {
        return Vec::new();
    }
    let (cx, cz) = (
        ((x0 + x1) / 2).div_euclid(REGION),
        ((z0 + z1) / 2).div_euclid(REGION),
    );
    (-1..=1)
        .flat_map(|dz| (-1..=1).map(move |dx| (cx + dx, cz + dz)))
        .flat_map(|(rx, rz)| region_nodes(seed, rx, rz))
        .filter_map(|n| fault_for_node(seed, &n))
        .filter(|fp| fp.in_aabb(x0, y0, z0, x1, y1, z1))
        .collect()
}

/// 判定方块是否可被断层富矿壁替换（`6a` 接入前兼容回退至 [`Palette::is_rock`]）。
pub fn is_ore_host(palette: &Palette, id: BlockId) -> bool {
    palette.is_rock(id)
}

/// 独立断层富矿壁强化阶段（紧随 `OreStage` 运行，不改 `ores.rs`）。
///
/// 仅对 `half_w <= |d| <= half_w + 2` 且满足 [`is_ore_host`] 的岩壁格，
/// 以 `SALT_A4_ORE_BOOST`（`8%..=14%`）替换为既有 8 种基础矿之一。
#[derive(Clone, Copy, Debug, Default)]
pub struct FaultOreBoostStage;

impl FaultOreBoostStage {
    /// 创建默认的断层富矿壁强化阶段。
    pub const fn new() -> Self {
        Self
    }

    /// 在给定可选 [`CaveMask`] 约束下执行富矿壁强化，严格跳过保护格与封壳格。
    pub fn apply_with_mask(
        &self,
        ctx: &GenCtx,
        mask: Option<&CaveMask>,
        chunk: &mut dyn ChunkAccess,
    ) {
        let (ox, oy, oz) = chunk.origin();
        let faults = faults_in_aabb(
            ctx.seed,
            ox,
            oy,
            oz,
            ox + SIZE - 1,
            oy + SIZE - 1,
            oz + SIZE - 1,
        );
        if faults.is_empty() {
            return;
        }
        let p = ctx.palette;
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let surf = ctx.height.surface(ctx.seed, x, z);
                let (y0, y1) = (
                    oy.max(A4_Y_MIN),
                    (oy + SIZE - 1).min(A4_Y_MAX).min(surf - 4),
                );
                let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
                for y in y0..=y1 {
                    let ly = (y - oy) as usize;
                    if mask.is_some_and(|m| m.is_protected(lx, ly, lz)) {
                        continue;
                    }
                    let Some(cur) = chunk.get(x, y, z) else {
                        continue;
                    };
                    if cur == p.air || cur == p.water || !is_ore_host(p, cur) {
                        continue;
                    }
                    let hit = faults.iter().find(|fp| {
                        fp.strike_t(x, z).abs() <= fp.half_len
                            && (fp.half_w..=fp.half_w + A4_ORE_WALL_DEPTH)
                                .contains(&fp.signed_distance(ctx.seed, x, y, z).abs())
                    });
                    if let Some(fp) = hit {
                        let h =
                            hash3_versioned(FAULT_VERSION, ctx.seed, SALT_A4_ORE_BOOST, x, y, z);
                        if below(h, 100) < fp.boost_percent(ctx.seed) {
                            chunk.set(x, y, z, p.ore[below(h.rotate_left(19), 8) as usize]);
                        }
                    }
                }
            }
        }
    }
}

impl Stage for FaultOreBoostStage {
    fn name(&self) -> &'static str {
        "fault-ore-boost"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        self.apply_with_mask(ctx, None, chunk);
    }
}

/// 16 等分单位圆整数方向表（半径 1000，供 `fault_ore_hook` 与 `cave_tectonic` 共用）。
pub(crate) const CIRCLE16: [(i64, i64); 16] = [
    (1000, 0),
    (924, 383),
    (707, 707),
    (383, 924),
    (0, 1000),
    (-383, 924),
    (-707, 707),
    (-924, 383),
    (-1000, 0),
    (-924, -383),
    (-707, -707),
    (-383, -924),
    (0, -1000),
    (383, -924),
    (707, -707),
    (924, -383),
];
