//! 喀斯特溶蚀系（A1 天坑竖井与 A2 钙华阶梯溶洞）的纯整数几何规格与盐值常量。
//!
//! 从 [`crate::cave_karst`] 拆出以保持单文件不超过 300 行；对外统一由 `cave_karst` 重导出。

use crate::cave_graph::CaveNode;
use crate::hash::{below, hash2_versioned, hash3_versioned};
use crate::lattice::Layer;
use crate::portals::PortalSpec;

pub(crate) const KARST_VERSION: u32 = 2;
pub(crate) const MIN_Y: i64 = 2;
pub(crate) const MIN_A1_BOT: i64 = 10;
pub(crate) const ROOF_MARGIN: i64 = 4;

const LEDGE_LUT: [i64; 8] = [0, 1, 1, 0, -1, -1, 0, 1];
const A2_DIRS: [(i64, i64); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];
const TAN_Q8: [i64; 8] = [13, 38, 64, 92, 121, 153, 190, 232];
const DIRS_4: [(i64, i64); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// A1 层状阶梯半径相位偏移盐值。
pub const SALT_A1_LEDGE: u32 = 0xE30;
/// A1 竖井壁面扭曲盐值。
pub const SALT_A1_WARP: u32 = 0xE31;
/// A1 底部崩积锥半径与高盐值。
pub const SALT_A1_CONE: u32 = 0xE32;
/// A1 螺旋岩架与深水缓冲池变体选择盐值。
pub const SALT_A1_POOL: u32 = 0xE33;
/// A2 8 方向廊道主轴盐值。
pub const SALT_A2_AXIS: u32 = 0xE38;
/// A2 弧形边坝扭曲盐值。
pub const SALT_A2_RIM_WARP: u32 = 0xE39;
/// A2 阶梯级高调制盐值。
pub const SALT_A2_STEP_H: u32 = 0xE3A;
/// A2 顶部钟乳石锚点盐值。
pub const SALT_A2_DRIP: u32 = 0xE3B;

const A1_WARP: Layer = Layer::new_versioned(KARST_VERSION, SALT_A1_WARP, 12, 2);
const A2_RIM_WARP: Layer = Layer::new_versioned(KARST_VERSION, SALT_A2_RIM_WARP, 8, 2);

/// 纯整数 `atan2` 近似，返回值域 `0..=63`。
pub fn atan2_int(dz: i64, dx: i64) -> i64 {
    let (ax, az) = (dx.abs(), dz.abs());
    let (hi, lo) = if ax >= az { (ax, az) } else { (az, ax) };
    if hi == 0 {
        return 0;
    }
    let ratio = lo * 256 / hi;
    let oct = TAN_Q8.iter().filter(|&&t| ratio >= t).count() as i64;
    match (dx >= 0, dz >= 0, ax >= az) {
        (true, true, true) => oct,
        (true, true, false) => 16 - oct,
        (false, true, false) => 16 + oct,
        (false, true, true) => 32 - oct,
        (false, false, true) => 32 + oct,
        (false, false, false) => 48 - oct,
        (true, false, false) => 48 + oct,
        (true, false, true) => (64 - oct) & 63,
    }
}

/// A1 天坑竖井的确定性几何规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct A1Spec {
    /// 竖井中心世界坐标 X。
    pub cx: i64,
    /// 竖井中心世界坐标 Z。
    pub cz: i64,
    /// 基准半径（`7..=17`，对应直径 `14..=34`）。
    pub r0: i64,
    /// 竖井底部高度（`>= 10`）。
    pub y_bot: i64,
    /// 竖井顶部高度。
    pub y_top: i64,
    /// 层状阶梯半径相位偏移。
    pub ledge_phase: i64,
    /// 底部崩积锥半径。
    pub r_cone: i64,
    /// 深度 `> 12` 时是否采用螺旋岩架变体（否则采用 `>= 3` 格深水缓冲池）。
    pub has_spiral: bool,
    /// 深水缓冲池深度（`3..=4`）。
    pub pool_depth: i64,
    /// 是否对齐地表 [`crate::portals::PortalKind::Sinkhole`] 入口（允许突破 `surface - 4`）。
    pub portal_aligned: bool,
}

impl A1Spec {
    /// 计算高度 `y` 处受阶梯 LUT 与 `v2` 扭曲调制后的竖井半径（钳制至 `7..=17`）。
    pub fn radius_at(&self, seed: i64, x: i64, y: i64, z: i64) -> i64 {
        let step = LEDGE_LUT[((y + self.ledge_phase) & 7) as usize];
        (self.r0 + step + A1_WARP.sample3(seed, x, y, z)).clamp(7, 17)
    }

    /// 竖井垂直总深度。
    pub const fn depth(&self) -> i64 {
        self.y_top - self.y_bot
    }

    /// 判定 `(dx, y, dz)` 是否位于螺旋岩架实体保护带（宽 `2..=3` 格）。
    pub fn is_spiral_ledge(&self, dx: i64, y: i64, dz: i64, d: i64, r: i64) -> bool {
        if !self.has_spiral || self.depth() <= 12 || y < self.y_bot || y > self.y_top {
            return false;
        }
        if d < r - 3 || d > r {
            return false;
        }
        let target = ((y - self.y_bot) * 3) & 63;
        let diff = (atan2_int(dz, dx) - target).rem_euclid(64);
        diff.min(64 - diff) <= 6
    }
}

fn build_a1(seed: i64, cx: i64, cz: i64, r0: i64, top: i64, bot: i64, portal: bool) -> A1Spec {
    let h = |salt| hash2_versioned(KARST_VERSION, seed, salt, cx, cz);
    let (r0, y_bot, hp) = (r0.clamp(7, 17), bot.max(MIN_A1_BOT), h(SALT_A1_POOL));
    A1Spec {
        cx,
        cz,
        r0,
        y_bot,
        y_top: top.max(y_bot),
        ledge_phase: below(h(SALT_A1_LEDGE), 8) as i64,
        r_cone: 3 + below(h(SALT_A1_CONE), r0.min(7) as u64 - 2) as i64,
        has_spiral: below(hp, 2) == 0,
        pool_depth: 3 + below(hp >> 8, 2) as i64,
        portal_aligned: portal,
    }
}

/// 由主干图 [`CaveNode`] 生成非入口 A1 竖井规格（严格封顶于 `surf - 4`）。
pub fn a1_spec_from_node(seed: i64, node: &CaveNode, surf: i64) -> A1Spec {
    let h = |s| hash3_versioned(KARST_VERSION, seed, s, node.x, node.y, node.z);
    let r0 = 7 + below(h(SALT_A1_LEDGE), 11) as i64;
    let top = (surf - ROOF_MARGIN).max(MIN_A1_BOT);
    let depth = (24 + below(h(SALT_A1_CONE), 47) as i64).min(top - MIN_A1_BOT);
    build_a1(seed, node.x, node.z, r0, top, top - depth.max(0), false)
}

/// 由地表 [`crate::portals::PortalKind::Sinkhole`] 规格生成与之对齐的 A1 竖井规格。
pub fn a1_spec_from_portal(seed: i64, p: &PortalSpec) -> A1Spec {
    let (cx, top, cz) = p.anchor;
    let max_d = (top - MIN_A1_BOT).max(0);
    let bot = p.throat_bottom.max(MIN_A1_BOT).min(top - 24.min(max_d));
    build_a1(seed, cx, cz, i64::from(p.radius), top, bot, true)
}

/// A2 钙华阶梯溶洞的确定性几何规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct A2Spec {
    /// 廊道起点世界坐标 X。
    pub x0: i64,
    /// 廊道起点世界坐标 Z。
    pub z0: i64,
    /// 起点最高阶梯基准底高。
    pub y_top: i64,
    /// 8 方向整数主轴 `(ux, uz)`。
    pub dir: (i64, i64),
    /// 廊道长度（`36..=72`）。
    pub length: i64,
    /// 半宽（`6..=11`）。
    pub half_width: i64,
    /// 拱高（`7..=12`）。
    pub arch_height: i64,
    /// 单级阶梯沿轴长度（`6..=7`）。
    pub step_len: i64,
}

impl A2Spec {
    /// 将世界 `(x, z)` 投影至廊道局部坐标 `(s, perp)`。
    pub const fn project(&self, x: i64, z: i64) -> (i64, i64) {
        let (dx, dz, (ux, uz)) = (x - self.x0, z - self.z0, self.dir);
        let (rs, rp) = (dx * ux + dz * uz, -dx * uz + dz * ux);
        if ux * ux + uz * uz == 2 {
            (rs * 181 / 256, rp * 181 / 256)
        } else {
            (rs, rp)
        }
    }

    /// 计算 `(x, z)` 处的阶梯底高 `y_step`（沿主轴弧形单调不增）。
    pub fn step_y(&self, seed: i64, x: i64, z: i64) -> i64 {
        let (s, perp) = self.project(x, z);
        let arc = (perp * perp) / (self.half_width * 2).max(1);
        let s_eff = (s + arc + A2_RIM_WARP.sample(seed, x, z)).clamp(0, self.length);
        self.y_top - s_eff / self.step_len
    }

    /// 判断 `(x, z)` 是否命中弧形边坝或下游防漏围堰。
    pub fn is_rim(&self, seed: i64, x: i64, z: i64) -> bool {
        let (s, perp) = self.project(x, z);
        if s <= 0 || s >= self.length || perp.abs() >= self.half_width - 1 {
            return true;
        }
        let warp = A2_RIM_WARP.sample(seed, x, z);
        if s % 6 == 0 || (perp.abs() + warp).rem_euclid(6) == 0 {
            return true;
        }
        let cur = self.step_y(seed, x, z);
        DIRS_4.iter().any(|&(dx, dz)| {
            let (ns, np) = self.project(x + dx, z + dz);
            ns < 0
                || ns > self.length
                || np.abs() >= self.half_width
                || self.step_y(seed, x + dx, z + dz) < cur
        })
    }

    /// 返回给定阶梯高与横向偏移处的拱顶高度。
    pub const fn ceil_y(&self, y_step: i64, perp: i64) -> i64 {
        let raw = self.half_width * self.half_width;
        let hw2 = if raw > 1 { raw } else { 1 };
        y_step + 1 + self.arch_height - (perp * perp * self.arch_height) / hw2
    }
}

/// 由主干图 [`CaveNode`] 生成 A2 钙华阶梯溶洞规格（严格保持于 `surf - 4` 以下）。
pub fn a2_spec_from_node(seed: i64, n: &CaveNode, surf: i64) -> A2Spec {
    let ha = hash3_versioned(KARST_VERSION, seed, SALT_A2_AXIS, n.x, n.y, n.z);
    let hs = hash3_versioned(KARST_VERSION, seed, SALT_A2_STEP_H, n.x, n.y, n.z);
    let length = 36 + below(ha.rotate_left(16), 37) as i64;
    let half_width = 6 + below(ha.rotate_left(32), 6) as i64;
    let arch_height = 7 + below(ha.rotate_left(48), 6) as i64;
    let step_len = 6 + (hs & 1) as i64;
    let max_top = (surf - ROOF_MARGIN - arch_height).max(MIN_Y + 4);
    let min_top = (MIN_Y + 2 + length / step_len).min(max_top);
    A2Spec {
        x0: n.x,
        z0: n.z,
        y_top: n.y.clamp(min_top, max_top),
        dir: A2_DIRS[below(ha, 8) as usize],
        length,
        half_width,
        arch_height,
        step_len,
    }
}
