//! A5 深根荧光菌穹与喇叭扩径巨根柱的纯整数几何定义。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xE60..=0xE63`），与 `v1` 隔离。

use crate::cave_graph::CaveNode;
use crate::cave_mask::CaveKind;
use crate::cave_zones::ZoneParams;
use crate::fault_ore_hook::CIRCLE16;
use crate::hash::{below, hash3_versioned};

const VER: u32 = 2;

/// A5 菌穹半轴盐值（`rx, rz ∈ [14, 24]`、`ry ∈ [12, 22]`）。
pub const SALT_A5_VAULT: u32 = 0xE60;
/// A5 根柱数盐值（`3..=6`）。
pub const SALT_A5_ROOT_COUNT: u32 = 0xE61;
/// A5 根柱锚点与扭曲路径盐值。
pub const SALT_A5_ROOT_ANCHOR: u32 = 0xE62;
/// A5 发光植被分布盐值（`12%`）。
pub const SALT_A5_GLOW: u32 = 0xE63;

const A5_MIN_HYDRO: i16 = 35;

/// A5 单根垂向巨根柱参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RootPillar {
    /// 锚点 X 坐标。
    pub ax: i64,
    /// 锚点 Z 坐标。
    pub az: i64,
    /// 底部锚入高度。
    pub y_bot: i64,
    /// 顶部锚入高度。
    pub y_top: i64,
    /// 扭曲偏移方向 X（`-1..=1`）。
    pub sway_x: i64,
    /// 扭曲偏移方向 Z（`-1..=1`）。
    pub sway_z: i64,
}

impl RootPillar {
    /// 返回指定高度 `y` 的中心与喇叭扩径半径 `r(y) = 1 + (edge_dist_sq <= 9 ? 2 : 0)`。
    pub fn slice(&self, y: i64) -> (i64, i64, i64) {
        let span = (self.y_top - self.y_bot).max(1);
        let rel = y - (self.y_bot + self.y_top) / 2;
        let ox = (rel * self.sway_x * 2 / span).clamp(-1, 1);
        let oz = (rel * self.sway_z * 2 / span).clamp(-1, 1);
        let edge = (y - self.y_bot).min(self.y_top - y).max(0);
        let r = 1 + if edge * edge <= 9 { 2 } else { 0 };
        (self.ax + ox, self.az + oz, r)
    }

    /// 判定体素是否属于该根柱（含顶/底 1 格锚入）。
    pub fn contains(&self, x: i64, y: i64, z: i64) -> bool {
        if y < self.y_bot - 1 || y > self.y_top + 1 {
            return false;
        }
        let (cx, cz, r) = self.slice(y.clamp(self.y_bot, self.y_top));
        (x - cx) * (x - cx) + (z - cz) * (z - cz) <= r * r
    }
}

/// A5 深根荧光菌穹参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FungalVault {
    /// 菌穹中心 X 坐标。
    pub cx: i64,
    /// 菌穹中心 Y 坐标。
    pub cy: i64,
    /// 菌穹中心 Z 坐标。
    pub cz: i64,
    /// X 半轴（`14..=24`）。
    pub rx: i64,
    /// Y 半轴（`12..=22`）。
    pub ry: i64,
    /// Z 半轴（`14..=24`）。
    pub rz: i64,
    /// 顶底贯通巨根柱列表（`3..=6` 根）。
    pub roots: Vec<RootPillar>,
}

impl FungalVault {
    /// 判定体素是否位于菌穹椭球腔体内。
    pub const fn is_inside(&self, x: i64, y: i64, z: i64) -> bool {
        let (dx, dy, dz) = (x - self.cx, y - self.cy, z - self.cz);
        let r2 = self.ry * self.ry;
        dx * dx * r2 / (self.rx * self.rx) + dz * dz * r2 / (self.rz * self.rz) + dy * dy <= r2
    }

    /// 判定体素是否属于任意一根巨根柱。
    pub fn is_root(&self, x: i64, y: i64, z: i64) -> bool {
        self.roots.iter().any(|r| r.contains(x, y, z))
    }

    /// 判定菌穹空气体素是否位于洞底或根基发光带候选位置。
    pub fn is_glow_candidate(&self, x: i64, y: i64, z: i64) -> bool {
        self.is_inside(x, y, z)
            && !self.is_root(x, y, z)
            && (!self.is_inside(x, y - 1, z) || self.is_root(x, y - 1, z))
    }

    /// 判定菌穹包围盒是否与给定世界包围盒相交。
    pub fn in_aabb(&self, x0: i64, y0: i64, z0: i64, x1: i64, y1: i64, z1: i64) -> bool {
        self.cx + self.rx + 2 >= x0
            && self.cx - self.rx - 2 <= x1
            && self.cz + self.rz + 2 >= z0
            && self.cz - self.rz - 2 <= z1
            && self.cy + self.ry + 2 >= y0
            && self.cy - self.ry - 2 <= y1
    }
}

/// 由 `A5FungalVault` 节点生成菌穹（严格要求 `hydro >= 35`）。
pub fn build_fungal_vault(seed: i64, node: &CaveNode, surf: i64) -> Option<FungalVault> {
    if node.kind != CaveKind::A5FungalVault
        || ZoneParams::sample(seed, node.x, node.z).hydro < A5_MIN_HYDRO
    {
        return None;
    }
    let h3 = |s, dx| hash3_versioned(VER, seed, s, node.x + dx, node.y, node.z);
    let hv = h3(SALT_A5_VAULT, 0);
    let hc = h3(SALT_A5_ROOT_COUNT, 0);
    let rx = 14 + below(hv, 11) as i64;
    let rz = 14 + below(hv.rotate_left(16), 11) as i64;
    let ry = 12 + below(hv.rotate_left(32), 11) as i64;
    let max_cy = (surf - 4 - ry).max(ry + 2).min(40);
    let cy = node.y.clamp(ry + 2, max_cy);
    let count = 3 + below(hc, 4) as usize;
    let base = below(hc.rotate_left(16), 16) as usize;
    let roots = (0..count)
        .map(|i| {
            let ha = h3(SALT_A5_ROOT_ANCHOR, i as i64);
            let dir = CIRCLE16[(base + i * 16 / count) % 16];
            let frac = 30 + below(ha, 26) as i64;
            let ax = node.x + dir.0 * (rx * frac / 100) / 1000;
            let az = node.z + dir.1 * (rz * frac / 100) / 1000;
            let (dx, dz, r2) = (ax - node.x, az - node.z, ry * ry);
            let used = dx * dx * r2 / (rx * rx) + dz * dz * r2 / (rz * rz);
            let half_h = ((r2 - used).max(1) as u64).isqrt() as i64;
            RootPillar {
                ax,
                az,
                y_bot: cy - half_h,
                y_top: cy + half_h,
                sway_x: below(ha.rotate_left(16), 3) as i64 - 1,
                sway_z: below(ha.rotate_left(24), 3) as i64 - 1,
            }
        })
        .collect();
    Some(FungalVault {
        cx: node.x,
        cy,
        cz: node.z,
        rx,
        ry,
        rz,
        roots,
    })
}
