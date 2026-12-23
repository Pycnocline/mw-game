//! 地下垂直三带划分、宏观地质域参数与显式 `v2` 低频噪声采样。
//!
//! 全部噪声层均绑定 `version = 2`（salt `0xE01..=0xE06`）并使用纯整数运算，
//! 与 `v1` 洞穴和熔岩阶段完全隔离。

use crate::lattice::Layer;

const ZONE_VERSION: u32 = 2;

/// 高热干燥域场盐值（间距 448）。
pub const SALT_ZONE_HEAT: u32 = 0xE01;
/// 高湿含水域场盐值（间距 448）。
pub const SALT_ZONE_HYDRO: u32 = 0xE02;
/// 强构造剪切域场盐值（间距 384）。
pub const SALT_ZONE_TECTONIC: u32 = 0xE03;
/// 域扭曲 X 偏移盐值（间距 192）。
pub const SALT_ZONE_WARP_X: u32 = 0xE04;
/// 域扭曲 Z 偏移盐值（间距 192）。
pub const SALT_ZONE_WARP_Z: u32 = 0xE05;
/// 局域 `deep_y` 转换线盐值（范围 `22..=26`）。
pub const SALT_ZONE_DEEP_Y: u32 = 0xE06;

const LAYER_HEAT: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_HEAT, 448, 100);
const LAYER_HYDRO: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_HYDRO, 448, 100);
const LAYER_TECTONIC: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_TECTONIC, 384, 100);
const LAYER_WARP_X: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_WARP_X, 192, 48);
const LAYER_WARP_Z: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_WARP_Z, 192, 48);
const LAYER_DEEP_Y: Layer = Layer::new_versioned(ZONE_VERSION, SALT_ZONE_DEEP_Y, 384, 2);

/// 地下垂直三带。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaveZone {
    /// 表岩溶渗流带：`surface - y <= 28` 或 `y >= 56`。
    Epikarst = 0,
    /// 中层溶蚀构造带：`deep_y <= y < 56` 且 `surface - y > 28`。
    MidKarst = 1,
    /// 深层宏观域：`y < deep_y`（`y <= 0` 恒保留基岩）。
    Deep = 2,
}

/// 深层宏观地质域分类。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeepDomain {
    /// 高热干燥火山域（`heat >= 55`）。
    Volcanic,
    /// 高湿承压含水域（`hydro >= 45`）。
    Aquifer,
    /// 强构造剪切域（`tectonic >= 40`）。
    Tectonic,
    /// 中性过渡域。
    Neutral,
}

/// 坐标处的地下宏观地质域参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneParams {
    /// 热场强度，`[-100, 100]`，`>= 55` 为高热干燥域。
    pub heat: i16,
    /// 含水场强度，`[-100, 100]`，`>= 45` 为高湿含水域。
    pub hydro: i16,
    /// 构造剪切场强度，`[-100, 100]`，`>= 40` 为强构造域。
    pub tectonic: i16,
    /// 局域深层转换高度，`22..=26`。
    pub deep_y: i16,
}

impl ZoneParams {
    /// 按 `version = 2` 低频域场采样 `(x, z)` 处的地质域参数。
    pub fn sample(seed: i64, x: i64, z: i64) -> Self {
        let wx = x.saturating_add(LAYER_WARP_X.sample(seed, x, z));
        let wz = z.saturating_add(LAYER_WARP_Z.sample(seed, x, z));
        Self {
            heat: LAYER_HEAT.sample(seed, wx, wz).clamp(-100, 100) as i16,
            hydro: LAYER_HYDRO.sample(seed, wx, wz).clamp(-100, 100) as i16,
            tectonic: LAYER_TECTONIC.sample(seed, wx, wz).clamp(-100, 100) as i16,
            deep_y: (24 + LAYER_DEEP_Y.sample(seed, wx, wz)).clamp(22, 26) as i16,
        }
    }
}

/// 依据地质域参数计算垂直三带归属。
pub const fn zone_at(surface: i64, y: i64, p: ZoneParams) -> CaveZone {
    if y < p.deep_y as i64 {
        CaveZone::Deep
    } else if surface.saturating_sub(y) <= 28 || y >= 56 {
        CaveZone::Epikarst
    } else {
        CaveZone::MidKarst
    }
}

/// 由地质域参数选取主导深层宏观域；无阈值命中时返回 [`DeepDomain::Neutral`]。
pub const fn dominant_deep_domain(p: ZoneParams) -> DeepDomain {
    let candidates = [
        (DeepDomain::Volcanic, p.heat - 55),
        (DeepDomain::Aquifer, p.hydro - 45),
        (DeepDomain::Tectonic, p.tectonic - 40),
    ];
    let (mut best, mut score, mut i) = (DeepDomain::Neutral, -1_i16, 0);
    while i < candidates.len() {
        let (domain, excess) = candidates[i];
        if excess >= 0 && excess > score {
            best = domain;
            score = excess;
        }
        i += 1;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_is_deterministic_bounded_and_covers_all_domains() {
        let (mut v, mut a, mut t, mut n) = (false, false, false, false);
        for gz in -10..=10 {
            for gx in -10..=10 {
                let (x, z) = (gx * 192 + 37, gz * 192 - 53);
                let p = ZoneParams::sample(42, x, z);
                assert_eq!(p, ZoneParams::sample(42, x, z));
                assert!((-100..=100).contains(&p.heat));
                assert!((-100..=100).contains(&p.hydro));
                assert!((-100..=100).contains(&p.tectonic));
                assert!((22..=26).contains(&p.deep_y));
                match dominant_deep_domain(p) {
                    DeepDomain::Volcanic => v = true,
                    DeepDomain::Aquifer => a = true,
                    DeepDomain::Tectonic => t = true,
                    DeepDomain::Neutral => n = true,
                }
            }
        }
        assert!(v && a && t && n, "missing domain: {v} {a} {t} {n}");
    }

    #[test]
    fn zone_at_boundaries() {
        let p = ZoneParams {
            heat: 0,
            hydro: 0,
            tectonic: 0,
            deep_y: 24,
        };
        assert_eq!(zone_at(64, -4, p), CaveZone::Deep);
        assert_eq!(zone_at(64, 0, p), CaveZone::Deep);
        assert_eq!(zone_at(64, 23, p), CaveZone::Deep);
        assert_eq!(zone_at(64, 24, p), CaveZone::MidKarst);
        assert_eq!(zone_at(64, 35, p), CaveZone::MidKarst);
        assert_eq!(zone_at(64, 36, p), CaveZone::Epikarst);
        assert_eq!(zone_at(100, 56, p), CaveZone::Epikarst);
        assert_eq!(zone_at(40, 24, p), CaveZone::Epikarst);
    }
}
