//! A3 塌陷穹顶大厅与二次贝塞尔天然石桥的纯整数几何定义。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xE50..=0xE53`），与 `v1` 隔离。

use crate::cave_graph::CaveNode;
use crate::cave_mask::CaveKind;
use crate::fault_ore_hook::CIRCLE16;
use crate::hash::{below, hash3_versioned};

const VER: u32 = 2;

/// A3 塌陷穹顶半轴盐值（`rx, rz ∈ [16, 32]`、`ry ∈ [18, 28]`）。
pub const SALT_A3_RADIUS: u32 = 0xE50;
/// A3 天然石桥数量盐值（`1..=2`）。
pub const SALT_A3_BRIDGE_COUNT: u32 = 0xE51;
/// A3 贝塞尔桥弧参数盐值。
pub const SALT_A3_BRIDGE_ARC: u32 = 0xE52;
/// A3 穹壁坡积裙带盐值（`0..=3`）。
pub const SALT_A3_TALUS: u32 = 0xE53;

/// A3 二次贝塞尔曲面石桥。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoneBridge {
    /// 沿二次贝塞尔曲线采样的中心折线点。
    pub pts: Vec<[i64; 3]>,
    /// 实心岩拱截面半径（`2..=3`）。
    pub radius: i64,
}

impl StoneBridge {
    /// 判定体素是否位于该石桥实心截面内。
    pub fn contains(&self, x: i64, y: i64, z: i64) -> bool {
        let r2 = self.radius * self.radius;
        self.pts
            .windows(2)
            .any(|w| seg_d2([x, y, z], w[0], w[1]) <= r2)
    }
}

/// A3 塌陷穹顶大厅参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollapseDome {
    /// 穹顶中心 X 坐标。
    pub cx: i64,
    /// 穹顶中心 Z 坐标。
    pub cz: i64,
    /// 平底地坪高度（`26..=44`）。
    pub y_floor: i64,
    /// X 半轴（`16..=32`）。
    pub rx: i64,
    /// Y 半轴（`18..=28`）。
    pub ry: i64,
    /// Z 半轴（`16..=32`）。
    pub rz: i64,
    /// 天然曲面石桥列表（`1..=2` 条）。
    pub bridges: Vec<StoneBridge>,
}

impl CollapseDome {
    /// 水平归一化值 `(dx^2*ry^2)/(rx^2) + (dz^2*ry^2)/(rz^2)`。
    pub const fn horiz(&self, x: i64, z: i64) -> i64 {
        let (dx, dz, r2) = (x - self.cx, z - self.cz, self.ry * self.ry);
        dx * dx * r2 / (self.rx * self.rx) + dz * dz * r2 / (self.rz * self.rz)
    }

    /// 判定体素是否位于上半球塌陷穹顶腔体内（`y >= y_floor`）。
    pub const fn is_inside(&self, x: i64, y: i64, z: i64) -> bool {
        let dy = y - self.y_floor;
        y >= self.y_floor && self.horiz(x, z) + dy * dy <= self.ry * self.ry
    }

    /// 判定坐标是否位于平底保护地坪层（`y == y_floor - 1`）。
    pub const fn is_floor(&self, x: i64, y: i64, z: i64) -> bool {
        y == self.y_floor - 1 && self.horiz(x, z) <= self.ry * self.ry
    }

    /// 判定体素是否命中任意一条受保护石桥。
    pub fn is_bridge(&self, x: i64, y: i64, z: i64) -> bool {
        self.bridges.iter().any(|b| b.contains(x, y, z))
    }

    /// 计算穹壁外沿坡积裙带高度（`0..=3`）；内圈 `min(rx, rz) - 4 >= 12` 保持平底。
    pub fn talus_h(&self, seed: i64, x: i64, z: i64) -> i64 {
        let ht = self.horiz(x, z);
        let max_t = self.ry * self.ry;
        let flat_r = (self.rx.min(self.rz) - 4).max(12);
        let (dx, dz) = (x - self.cx, z - self.cz);
        if ht > max_t || dx * dx + dz * dz <= flat_r * flat_r || ht * 100 < max_t * 68 {
            return 0;
        }
        below(
            hash3_versioned(VER, seed, SALT_A3_TALUS, x, self.y_floor, z),
            4,
        ) as i64
    }

    /// 判定穹顶包围盒是否与给定世界包围盒相交。
    pub fn in_aabb(&self, x0: i64, y0: i64, z0: i64, x1: i64, y1: i64, z1: i64) -> bool {
        let pad = 4;
        self.cx + self.rx + pad >= x0
            && self.cx - self.rx - pad <= x1
            && self.cz + self.rz + pad >= z0
            && self.cz - self.rz - pad <= z1
            && self.y_floor + self.ry + pad >= y0
            && self.y_floor - 2 <= y1
    }
}

/// 由 `A3CollapseDome` 节点生成塌陷穹顶参数及 `1..=2` 条锚壁曲面石桥。
pub fn dome_for_node(seed: i64, node: &CaveNode, surf: i64) -> Option<CollapseDome> {
    if node.kind != CaveKind::A3CollapseDome {
        return None;
    }
    let h3 = |s, dx| hash3_versioned(VER, seed, s, node.x + dx, node.y, node.z);
    let hr = h3(SALT_A3_RADIUS, 0);
    let hc = h3(SALT_A3_BRIDGE_COUNT, 0);
    let rx = 16 + below(hr, 17) as i64;
    let rz = 16 + below(hr.rotate_left(16), 17) as i64;
    let ry = 18 + below(hr.rotate_left(32), 11) as i64;
    let y_floor = 26 + below(hr.rotate_left(48), 19) as i64;
    let anchor_y = (y_floor + ry * 2 / 3).min((surf - 6).max(y_floor + 8));
    let mut dome = CollapseDome {
        cx: node.x,
        cz: node.z,
        y_floor,
        rx,
        ry,
        rz,
        bridges: Vec::new(),
    };
    let count = 1 + (hc & 1) as usize;
    let base = below(hc.rotate_left(8), 16) as usize;
    for i in 0..count {
        let ha = h3(SALT_A3_BRIDGE_ARC, i as i64);
        let dir = CIRCLE16[(base + i * 4) % 16];
        let ws = (1..=rx.max(rz) + 2)
            .find(|&s| {
                let px = node.x + dir.0 * s / 1000;
                let pz = node.z + dir.1 * s / 1000;
                !dome.is_inside(px, anchor_y, pz)
            })
            .unwrap_or(rx.min(rz))
            + 1;
        let p0 = [
            node.x - dir.0 * ws / 1000,
            anchor_y,
            node.z - dir.1 * ws / 1000,
        ];
        let p2 = [
            node.x + dir.0 * ws / 1000,
            anchor_y,
            node.z + dir.1 * ws / 1000,
        ];
        let raw_lat = below(ha, 9) as i64 - 4;
        let lat = if raw_lat == 0 { 3 } else { raw_lat };
        let rise = 1 + below(ha.rotate_left(16), 3) as i64;
        let p1 = [
            node.x - dir.1 * lat / 1000,
            (anchor_y + rise).min((surf - 6).max(anchor_y)),
            node.z + dir.0 * lat / 1000,
        ];
        let pts = (0..=16_i64)
            .map(|t| {
                let u = 16 - t;
                [0, 1, 2].map(|k| (u * u * p0[k] + 2 * u * t * p1[k] + t * t * p2[k]) / 256)
            })
            .collect();
        dome.bridges.push(StoneBridge {
            pts,
            radius: 2 + below(ha.rotate_left(32), 2) as i64,
        });
    }
    Some(dome)
}

fn seg_d2(p: [i64; 3], a: [i64; 3], b: [i64; 3]) -> i64 {
    let (abx, aby, abz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let l2 = abx * abx + aby * aby + abz * abz;
    let t = if l2 == 0 {
        0
    } else {
        (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby + (p[2] - a[2]) * abz) * 64 / l2).clamp(0, 64)
    };
    let dx = p[0] * 64 - (a[0] * 64 + abx * t);
    let dy = p[1] * 64 - (a[1] * 64 + aby * t);
    let dz = p[2] * 64 - (a[2] * 64 + abz * t);
    (dx * dx + dy * dy + dz * dz + 2048) / 4096
}
