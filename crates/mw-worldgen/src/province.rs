//! 生成器 v2 地貌省枚举、采样契约与出生点平缓过渡函数。
//!
//! 全部采样使用显式 `version = 2` 噪声层与纯整数运算，避免污染 `v1` 散列流。

use crate::access::SIZE;
use crate::lattice::Layer;

const PROV_VERSION: u32 = 2;

/// 原点附近强制保持标准地貌的半径。
pub const CALM_NEAR: i64 = 200;
/// 原点外围从标准地貌过渡到完整地貌省权重的结束半径。
pub const CALM_FAR: i64 = 600;

/// 构造场噪声盐值（间距 768，振幅 1000）。
pub const SALT_PROV_TECTONIC: u32 = 0xD00;
/// 喀斯特场噪声盐值（间距 512，振幅 1000）。
pub const SALT_PROV_KARST: u32 = 0xD01;
/// 干旱红崖/雅丹场噪声盐值（间距 512，振幅 1000）。
pub const SALT_PROV_ARID: u32 = 0xD02;
/// 火山海岸场噪声盐值（间距 768，振幅 1000）。
pub const SALT_PROV_VOLCANIC: u32 = 0xD03;
/// 热泉钙华场噪声盐值（间距 640，振幅 1000）。
pub const SALT_PROV_THERMAL: u32 = 0xD04;
/// 地貌省域扭曲 X 偏移盐值（间距 256，振幅 48）。
pub const SALT_PROV_WARP_X: u32 = 0xD05;
/// 地貌省域扭曲 Z 偏移盐值（间距 256，振幅 48）。
pub const SALT_PROV_WARP_Z: u32 = 0xD06;

/// 1 字节 `repr(u8)`，按 256 B/瓦片挂入 `columns.rs` Tile。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LandformProvince {
    /// 标准地貌。
    Standard = 0,
    /// 喀斯特峰林与天生石桥省。
    KarstTowers = 1,
    /// 红崖台地与一线天窄峡省。
    MesaSlot = 2,
    /// 风蚀雅丹与顶盖石林省。
    YardangField = 3,
    /// 冰川 U 形谷与冰斗省。
    GlacialValley = 4,
    /// 钙华彩池与热泉阶地省。
    Travertine = 5,
    /// 火山口湖与阶梯海崖省。
    VolcanicCoast = 6,
    /// 冲积扇、阶地与辫状河平原省。
    AlluvialPlain = 7,
}

impl LandformProvince {
    /// 返回该地貌省在 `chunk_mask` 中的位掩码。
    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }
}

/// 单列地貌省采样结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProvinceSample {
    /// 主导地貌省。
    pub province: LandformProvince,
    /// 地貌省权重，范围 `0..=1024`。
    pub weight_q10: i64,
}

/// 只读地貌省来源：必须是种子与水平坐标的纯函数。
pub trait ProvinceSource: Send + Sync {
    /// 采样 `(x, z)` 处的主导地貌省与过渡权重。
    fn sample(&self, seed: i64, x: i64, z: i64) -> ProvinceSample;
    /// 返回以 `(ox, oz)` 为西北角的区块列内可能出现的地貌省位掩码。
    fn chunk_mask(&self, seed: i64, ox: i64, oz: i64) -> u8;
}

/// 原点附近平缓权重（防溢出，返回 `0..=1024`）。
pub fn calm_weight(x: i64, z: i64) -> i64 {
    if x.unsigned_abs() > 1024 || z.unsigned_abs() > 1024 {
        return 1024;
    }
    let d = (x * x + z * z).isqrt();
    let t = ((d - CALM_NEAR) * 1024 / (CALM_FAR - CALM_NEAR)).clamp(0, 1024);
    t * t * (3072 - 2 * t) / (1024 * 1024)
}

/// 始终返回标准地貌的占位来源（供 v1 或测试使用）。
#[derive(Clone, Copy, Debug, Default)]
pub struct StandardProvinces;

impl ProvinceSource for StandardProvinces {
    fn sample(&self, _seed: i64, _x: i64, _z: i64) -> ProvinceSample {
        ProvinceSample {
            province: LandformProvince::Standard,
            weight_q10: 0,
        }
    }

    fn chunk_mask(&self, _seed: i64, _ox: i64, _oz: i64) -> u8 {
        LandformProvince::Standard.bit()
    }
}

/// 默认 v2 分层噪声地貌省来源。
#[derive(Clone, Copy, Debug)]
pub struct LayeredProvinces {
    tectonic: Layer,
    karst: Layer,
    arid: Layer,
    volcanic: Layer,
    thermal: Layer,
    warp_x: Layer,
    warp_z: Layer,
}

impl Default for LayeredProvinces {
    fn default() -> Self {
        let l = |salt, sp, amp| Layer::new_versioned(PROV_VERSION, salt, sp, amp);
        Self {
            tectonic: l(SALT_PROV_TECTONIC, 768, 1000),
            karst: l(SALT_PROV_KARST, 512, 1000),
            arid: l(SALT_PROV_ARID, 512, 1000),
            volcanic: l(SALT_PROV_VOLCANIC, 768, 1000),
            thermal: l(SALT_PROV_THERMAL, 640, 1000),
            warp_x: l(SALT_PROV_WARP_X, 256, 48),
            warp_z: l(SALT_PROV_WARP_Z, 256, 48),
        }
    }
}

fn strength(v: i64, threshold: i64) -> i64 {
    if v <= threshold {
        0
    } else {
        ((v - threshold) * 1024 / (1000 - threshold)).clamp(0, 1024)
    }
}

impl ProvinceSource for LayeredProvinces {
    fn sample(&self, seed: i64, x: i64, z: i64) -> ProvinceSample {
        let calm = calm_weight(x, z);
        if calm == 0 {
            return ProvinceSample {
                province: LandformProvince::Standard,
                weight_q10: 0,
            };
        }
        let wx = x.saturating_add(self.warp_x.sample(seed, x, z));
        let wz = z.saturating_add(self.warp_z.sample(seed, x, z));
        let (tec, kar, ari) = (
            self.tectonic.sample(seed, wx, wz),
            self.karst.sample(seed, wx, wz),
            self.arid.sample(seed, wx, wz),
        );
        let (vol, thm) = (
            self.volcanic.sample(seed, wx, wz),
            self.thermal.sample(seed, wx, wz),
        );
        let cands = [
            (LandformProvince::KarstTowers, strength(kar, 220)),
            (LandformProvince::MesaSlot, strength(ari, 240)),
            (LandformProvince::YardangField, strength(-ari, 320)),
            (LandformProvince::GlacialValley, strength(tec, 260)),
            (LandformProvince::Travertine, strength(thm, 240)),
            (LandformProvince::VolcanicCoast, strength(vol, 260)),
            (LandformProvince::AlluvialPlain, strength(-tec, 260)),
        ];
        let (mut prov, mut raw) = (LandformProvince::Standard, 0_i64);
        for (p, r) in cands {
            if r > raw {
                (prov, raw) = (p, r);
            }
        }
        let weight_q10 = (raw * calm / 1024).clamp(0, 1024);
        if weight_q10 == 0 {
            ProvinceSample {
                province: LandformProvince::Standard,
                weight_q10: 0,
            }
        } else {
            ProvinceSample {
                province: prov,
                weight_q10,
            }
        }
    }

    fn chunk_mask(&self, seed: i64, ox: i64, oz: i64) -> u8 {
        (0..SIZE).fold(0_u8, |m, dz| {
            (0..SIZE).fold(m, |m, dx| {
                m | self.sample(seed, ox + dx, oz + dz).province.bit()
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn province_size_and_calm_weight_bounds() {
        assert_eq!(std::mem::size_of::<LandformProvince>(), 1);
        assert_eq!(calm_weight(0, 0), 0);
        assert_eq!(calm_weight(200, 0), 0);
        assert_eq!(calm_weight(400, 0), 512);
        assert_eq!(calm_weight(600, 0), 1024);
        assert_eq!(calm_weight(i64::MAX / 2, 0), 1024);
        assert_eq!(calm_weight(i64::MIN / 2, 123), 1024);
    }

    #[test]
    fn layered_provinces_respect_calm_zone_and_chunk_mask() {
        let src = LayeredProvinces::default();
        for (x, z) in [(0, 0), (150, -100), (-200, 0)] {
            assert_eq!(
                src.sample(42, x, z),
                ProvinceSample {
                    province: LandformProvince::Standard,
                    weight_q10: 0
                }
            );
        }
        let s = src.sample(42, 912, -740);
        assert_eq!(s, src.sample(42, 912, -740));
        assert!((0..=1024).contains(&s.weight_q10));
        let mask = src.chunk_mask(42, 912, -752);
        for dz in 0..SIZE {
            for dx in 0..SIZE {
                assert_ne!(mask & src.sample(42, 912 + dx, -752 + dz).province.bit(), 0);
            }
        }
    }
}
