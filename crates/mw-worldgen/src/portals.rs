//! 地表-地下六类耦合入口的只读查询契约与确定性锚点枚举。
//!
//! 仅使用显式 `version = 2` 的 [`hash2_versioned`] 与纯整数运算，不执行体素雕刻。

use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned};
use crate::province::{calm_weight, LandformProvince};
use crate::terrain::SEA_LEVEL;

const PORTAL_VERSION: u32 = 2;

/// 天坑落水洞位置盐值。
pub const SALT_PORTAL_SINK_POS: u32 = 0xF00;
/// 天坑落水洞参数盐值。
pub const SALT_PORTAL_SINK_PRM: u32 = 0xF01;
/// 伏流消水洞位置盐值。
pub const SALT_PORTAL_STREAM_POS: u32 = 0xF04;
/// 伏流消水洞参数盐值。
pub const SALT_PORTAL_STREAM_PRM: u32 = 0xF05;
/// 岩溶涌泉位置盐值。
pub const SALT_PORTAL_RESURG_POS: u32 = 0xF08;
/// 岩溶涌泉参数盐值。
pub const SALT_PORTAL_RESURG_PRM: u32 = 0xF09;
/// 断崖洞口位置盐值。
pub const SALT_PORTAL_CLIFF_POS: u32 = 0xF0C;
/// 断崖洞口参数盐值。
pub const SALT_PORTAL_CLIFF_PRM: u32 = 0xF0D;
/// 海蚀穿洞位置盐值。
pub const SALT_PORTAL_SEA_POS: u32 = 0xF10;
/// 海蚀穿洞参数盐值。
pub const SALT_PORTAL_SEA_PRM: u32 = 0xF11;
/// 地热裂隙位置盐值（v2 流，与 v1 其他用途按版本隔离）。
pub const SALT_PORTAL_FISSURE_POS: u32 = 0xF14;
/// 地热裂隙参数盐值（v2 流，与 v1 其他用途按版本隔离）。
pub const SALT_PORTAL_FISSURE_PRM: u32 = 0xF15;

const SALTS: [(u32, u32); 6] = [
    (SALT_PORTAL_SINK_POS, SALT_PORTAL_SINK_PRM),
    (SALT_PORTAL_STREAM_POS, SALT_PORTAL_STREAM_PRM),
    (SALT_PORTAL_RESURG_POS, SALT_PORTAL_RESURG_PRM),
    (SALT_PORTAL_CLIFF_POS, SALT_PORTAL_CLIFF_PRM),
    (SALT_PORTAL_SEA_POS, SALT_PORTAL_SEA_PRM),
    (SALT_PORTAL_FISSURE_POS, SALT_PORTAL_FISSURE_PRM),
];
const CELL_REACH: [(i64, i64); 6] = [
    (160, 26),
    (128, 14),
    (160, 14),
    (96, 16),
    (128, 18),
    (160, 20),
];
const DIR_Q8: [(i32, i32); 8] = [
    (256, 0),
    (181, 181),
    (0, 256),
    (-181, 181),
    (-256, 0),
    (-181, -181),
    (0, -256),
    (181, -181),
];

/// 六类地表-地下耦合入口原型。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PortalKind {
    /// 天坑落水洞。
    Sinkhole = 0,
    /// 伏流消水洞。
    SinkingStream = 1,
    /// 岩溶涌泉。
    ResurgenceSpring = 2,
    /// 断崖洞口。
    CliffMouth = 3,
    /// 海蚀穿洞。
    SeaCave = 4,
    /// 地热裂隙。
    ThermalFissure = 5,
}

impl PortalKind {
    /// 全部六类入口，顺序固定。
    pub const ALL: [PortalKind; 6] = [
        Self::Sinkhole,
        Self::SinkingStream,
        Self::ResurgenceSpring,
        Self::CliffMouth,
        Self::SeaCave,
        Self::ThermalFissure,
    ];

    /// 返回该类入口的位置盐值与参数盐值。
    pub const fn salts(self) -> (u32, u32) {
        SALTS[self as usize]
    }

    /// 返回该类入口的固定网格边长与外扩影响半径 `(cell, reach)`。
    pub const fn cell_reach(self) -> (i64, i64) {
        CELL_REACH[self as usize]
    }
}

/// 单个耦合入口的只读几何与语义规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalSpec {
    /// 入口类型。
    pub kind: PortalKind,
    /// 地表锚点世界坐标 `(x, y, z)`。
    pub anchor: (i64, i64, i64),
    /// 入口朝向单位向量（乘 256 的整数近似）。
    pub dir_q8: (i32, i32),
    /// 水平影响半径（格）。
    pub radius: i32,
    /// 竖喉/洞口顶部高度。
    pub throat_top: i64,
    /// 竖喉/洞口底部高度。
    pub throat_bottom: i64,
    /// 是否含水。
    pub has_water: bool,
    /// 是否需要在远景包络中下探高度。
    pub drops_far_height: bool,
    /// 入口关联的主导地貌省。
    pub province: LandformProvince,
}

/// 只读耦合入口来源：必须是坐标与种子的纯函数。
pub trait PortalSource: Send + Sync {
    /// 枚举与水平包围盒 `[x0..=x1, z0..=z1]` 相交的入口规格。
    fn portals_in(&self, ctx: &GenCtx, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<PortalSpec>;
    /// 若 `(x, z)` 位于需放开洞顶保护的入口列上，返回允许雕刻的最低 Y。
    fn roof_unlock_y(&self, ctx: &GenCtx, x: i64, z: i64) -> Option<i64>;
}

/// 空入口来源，供 v1 或骨架阶段使用。
#[derive(Clone, Copy, Debug, Default)]
pub struct NoPortals;

impl PortalSource for NoPortals {
    fn portals_in(&self, _ctx: &GenCtx, _x0: i64, _z0: i64, _x1: i64, _z1: i64) -> Vec<PortalSpec> {
        Vec::new()
    }
    fn roof_unlock_y(&self, _ctx: &GenCtx, _x: i64, _z: i64) -> Option<i64> {
        None
    }
}

/// 按固定 `CELL + REACH` 网格枚举候选入口锚点的默认只读实现。
#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultPortals;

fn build_spec(ctx: &GenCtx, kind: PortalKind, cx: i64, cz: i64) -> Option<PortalSpec> {
    let (cell, reach) = kind.cell_reach();
    let (pos_salt, prm_salt) = kind.salts();
    let hp = hash2_versioned(PORTAL_VERSION, ctx.seed, pos_salt, cx, cz);
    let hr = hash2_versioned(PORTAL_VERSION, ctx.seed, prm_salt, cx, cz);
    let pad = reach.min(cell / 4);
    let span = (cell - 2 * pad).max(1) as u64;
    let ax = cx * cell + pad + below(hp, span) as i64;
    let az = cz * cell + pad + below(hp.rotate_left(23), span) as i64;
    if calm_weight(ax, az) == 0 {
        return None;
    }
    let dir_q8 = DIR_Q8[below(hr, DIR_Q8.len() as u64) as usize];
    let top = ctx.height.surface(ctx.seed, ax, az);
    let r_off = |n| below(hr.rotate_left(8), n) as i32;
    let (radius, throat_bottom, has_water, drops_far_height, province) = match kind {
        PortalKind::Sinkhole => (
            10 + r_off(13),
            28 + below(hr.rotate_left(16), 17) as i64,
            false,
            true,
            LandformProvince::KarstTowers,
        ),
        PortalKind::SinkingStream => (
            3 + r_off(3),
            (top - 18).max(24),
            true,
            false,
            LandformProvince::GlacialValley,
        ),
        PortalKind::ResurgenceSpring => (
            3 + r_off(3),
            SEA_LEVEL - 4,
            true,
            false,
            LandformProvince::KarstTowers,
        ),
        PortalKind::CliffMouth => (
            3 + r_off(5),
            (top - 10).max(20),
            false,
            false,
            LandformProvince::MesaSlot,
        ),
        PortalKind::SeaCave => (
            3 + r_off(4),
            SEA_LEVEL - 6,
            true,
            false,
            LandformProvince::VolcanicCoast,
        ),
        PortalKind::ThermalFissure => {
            let r = 3 + r_off(4);
            let len = 16 + below(hr.rotate_left(24), 21);
            (
                r,
                12 + below(hr.rotate_left(16), 13) as i64,
                false,
                len >= 24 && r >= 5,
                LandformProvince::Travertine,
            )
        }
    };
    Some(PortalSpec {
        kind,
        anchor: (ax, top, az),
        dir_q8,
        radius,
        throat_top: top,
        throat_bottom,
        has_water,
        drops_far_height,
        province,
    })
}

impl PortalSource for DefaultPortals {
    fn portals_in(&self, ctx: &GenCtx, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<PortalSpec> {
        let mut out = Vec::new();
        for kind in PortalKind::ALL {
            let (cell, reach) = kind.cell_reach();
            for cz in (z0 - reach).div_euclid(cell)..=(z1 + reach).div_euclid(cell) {
                for cx in (x0 - reach).div_euclid(cell)..=(x1 + reach).div_euclid(cell) {
                    if let Some(s) = build_spec(ctx, kind, cx, cz) {
                        let r = i64::from(s.radius);
                        if s.anchor.0 + r >= x0
                            && s.anchor.0 - r <= x1
                            && s.anchor.2 + r >= z0
                            && s.anchor.2 - r <= z1
                        {
                            out.push(s);
                        }
                    }
                }
            }
        }
        out.sort_by_key(|s| (s.kind as u8, s.anchor.0, s.anchor.2, s.anchor.1));
        out
    }

    fn roof_unlock_y(&self, ctx: &GenCtx, x: i64, z: i64) -> Option<i64> {
        self.portals_in(ctx, x, z, x, z)
            .into_iter()
            .filter(|s| {
                let (dx, dz, r) = (x - s.anchor.0, z - s.anchor.2, i64::from(s.radius));
                dx * dx + dz * dz <= r * r
            })
            .map(|s| s.throat_bottom)
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::WorldGen;
    use crate::palette::Palette;
    use mw_world::Registry;

    #[test]
    fn default_portals_are_deterministic_and_avoid_calm_zone() {
        let mut reg = Registry::new();
        let gen = WorldGen::standard(7, Palette::register(&mut reg).unwrap());
        let (ctx, src) = (gen.ctx(), DefaultPortals);
        assert!(src.portals_in(&ctx, -100, -100, 100, 100).is_empty());
        let a = src.portals_in(&ctx, -600, -600, 600, 600);
        assert!(a.iter().all(|s| calm_weight(s.anchor.0, s.anchor.2) > 0));
        assert_eq!(a, src.portals_in(&ctx, -600, -600, 600, 600));
        for kind in PortalKind::ALL {
            assert!(a.iter().any(|s| s.kind == kind), "missing {kind:?}");
        }
        assert!(src
            .roof_unlock_y(&ctx, a[0].anchor.0, a[0].anchor.2)
            .is_some());
    }
}
