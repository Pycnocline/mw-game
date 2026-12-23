//! Tier 1B 高塔原型规格、归一化权重、生态门控与包围盒计算。

use super::skywatch;
use crate::metrics::SiteMetrics;
use crate::sieve::dist_sq_i128;
use crate::weather::AgeProfile;
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::{below, hash3_versioned};

/// 悬链浮空吊塔允许生成的最小距原点水平半径（格）。
pub const SKYWATCH_MIN_RADIUS: i64 = 400;

/// Tier 1B 五座高塔与纵深地标原型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum TowerArchetype {
    /// 悬臂烽火信号塔（`11×11`，`H = 26..=38`，`384/280‰`）。
    CantileverBeacon = 0,
    /// 断旋观星残塔（圆形 `13×13`，`H = 30..=44`，`512/220‰`）。
    SpiralObservatory = 1,
    /// 跨谷石拱门楼塔（跨度 `18..=34`，宽 `7`，双塔 `H = 22..=32`，`512/200‰`）。
    CanyonViaduct = 2,
    /// 玄武岩地热排汽尖塔（`11×11`，`H = 24..=36`，`512/180‰`）。
    GeothermalSpire = 3,
    /// 悬链浮空吊塔（仅 `r >= 400`，地锚 `7×7`，空中 `13×13×20`，悬高 `24..=40`，`768/120‰`）。
    ChainSkywatch = 4,
}

/// 纯整数折算权重：`p_eff = p_orig × (384 / cell_orig)²`。
pub const fn tower_p_eff_permille(p_orig: i64, cell_orig: i64) -> u64 {
    ((p_orig * 384 * 384) / (cell_orig * cell_orig)) as u64
}

/// 五座高塔在 `cell = 384` 下的归一化权重常量表（下标与 [`TowerArchetype`] 一致）。
pub const TOWER_WEIGHTS: [u64; 5] = [
    tower_p_eff_permille(280, 384),
    tower_p_eff_permille(220, 512),
    tower_p_eff_permille(200, 512),
    tower_p_eff_permille(180, 512),
    tower_p_eff_permille(120, 768),
];

/// 由站点标识确定性派生的单座高塔几何参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TowerParams {
    /// 主塔高度或浮空塔悬高（格）。
    pub main_h: i16,
    /// 桥塔半跨度（仅 `CanyonViaduct` 生效，`9..=17`，总跨 `18..=34`）。
    pub half_span: i16,
    /// 主轴是否沿 Z 方向旋转（0 = X，1 = Z）。
    pub along_z: bool,
}

impl TowerParams {
    /// 依据 `site_id` 确定性推导单座高塔的尺寸参数。
    pub fn from_site_id(site_id: u64, arch: TowerArchetype) -> Self {
        let roll = |slot: u32, n: u64| {
            below(
                hash3_versioned(
                    1,
                    site_id as i64,
                    0x5457_5000 + slot,
                    (site_id >> 32) as i64,
                    arch as i64,
                    site_id as i64,
                ),
                n,
            ) as i16
        };
        let main_h = match arch {
            TowerArchetype::CantileverBeacon => 26 + roll(0, 13),
            TowerArchetype::SpiralObservatory => 30 + roll(0, 15),
            TowerArchetype::CanyonViaduct => 22 + roll(0, 11),
            TowerArchetype::GeothermalSpire => 24 + roll(0, 13),
            TowerArchetype::ChainSkywatch => 24 + roll(0, 17),
        };
        let half_span = 9 + roll(1, 9);
        let along_z = roll(2, 2) == 1;
        Self {
            main_h,
            half_span,
            along_z,
        }
    }
}

impl TowerArchetype {
    /// 全部五座高塔原型。
    pub const ALL: [Self; 5] = [
        Self::CantileverBeacon,
        Self::SpiralObservatory,
        Self::CanyonViaduct,
        Self::GeothermalSpire,
        Self::ChainSkywatch,
    ];

    /// 由 `u16` 编号解析原型。
    pub const fn from_u16(raw: u16) -> Option<Self> {
        match raw {
            0 => Some(Self::CantileverBeacon),
            1 => Some(Self::SpiralObservatory),
            2 => Some(Self::CanyonViaduct),
            3 => Some(Self::GeothermalSpire),
            4 => Some(Self::ChainSkywatch),
            _ => None,
        }
    }

    /// 稳定的字符串标识（用于日志、远景名称与测试断言）。
    pub const fn id(self) -> &'static str {
        match self {
            Self::CantileverBeacon => "tower_cantilever_beacon",
            Self::SpiralObservatory => "tower_spiral_observatory",
            Self::CanyonViaduct => "tower_canyon_viaduct",
            Self::GeothermalSpire => "tower_geothermal_spire",
            Self::ChainSkywatch => "tower_chain_skywatch",
        }
    }

    /// 归一化权重。
    pub const fn weight(self) -> u64 {
        TOWER_WEIGHTS[self as usize]
    }

    /// 是否允许结构内部保留真实水/熔岩（Pass F 安全兜底跳过流体固化）。
    pub const fn allows_water(self) -> bool {
        matches!(self, Self::CanyonViaduct | Self::GeothermalSpire)
    }

    /// 按生态、水域及距原点距离判定该原型是否允许生成。
    pub fn is_valid_for(self, center: [i64; 2], m: &SiteMetrics) -> bool {
        match self {
            Self::CantileverBeacon => {
                matches!(
                    m.dominant_biome,
                    Biome::Meadow
                        | Biome::Highland
                        | Biome::LavenderHills
                        | Biome::SnowRidge
                        | Biome::Scrub
                ) && m.water_permille <= 250
            }
            Self::SpiralObservatory => {
                matches!(
                    m.dominant_biome,
                    Biome::LavenderHills
                        | Biome::GoldenWood
                        | Biome::BirchForest
                        | Biome::Highland
                        | Biome::RedSand
                ) && m.water_permille <= 250
            }
            Self::CanyonViaduct => {
                matches!(
                    m.dominant_biome,
                    Biome::Riverbank | Biome::Highland | Biome::RedSand | Biome::Scrub
                ) && m.water_permille <= 400
            }
            Self::GeothermalSpire => {
                matches!(
                    m.dominant_biome,
                    Biome::SteamForest | Biome::Tundra | Biome::SnowRidge | Biome::RedSand
                ) && m.dominant_biome.relief().hills >= 60
                    && m.water_permille <= 250
            }
            Self::ChainSkywatch => {
                let r_min = i128::from(SKYWATCH_MIN_RADIUS);
                dist_sq_i128(center, [0, 0]) >= r_min * r_min
                    && matches!(
                        m.dominant_biome,
                        Biome::Highland | Biome::Rainforest | Biome::SnowRidge | Biome::RedSand
                    )
                    && m.water_permille <= 350
            }
        }
    }
}

/// 按归一化权重从合法候选池确定性抽选高塔原型。
pub fn select_tower_archetype(
    seed: i64,
    site_id: u64,
    center: [i64; 2],
    m: &SiteMetrics,
) -> Option<TowerArchetype> {
    let mut pool = Vec::with_capacity(5);
    let mut total = 0u64;
    for arch in TowerArchetype::ALL {
        if arch.is_valid_for(center, m) {
            let bonus = match (arch, m.dominant_biome) {
                (TowerArchetype::CantileverBeacon, Biome::Highland | Biome::SnowRidge) => 40,
                (TowerArchetype::GeothermalSpire, Biome::SteamForest | Biome::SnowRidge) => 35,
                (TowerArchetype::ChainSkywatch, Biome::Highland | Biome::Rainforest) => 15,
                _ => 0,
            };
            let w = arch.weight() + bonus;
            pool.push((arch, w));
            total += w;
        }
    }
    if total == 0 {
        return None;
    }
    let roll = below(
        hash3_versioned(
            1,
            seed,
            0x5457_5231,
            (site_id >> 32) as i64,
            0,
            site_id as i64,
        ),
        total,
    );
    let mut acc = 0u64;
    for (arch, w) in pool {
        acc += w;
        if roll < acc {
            return Some(arch);
        }
    }
    None
}

/// 计算指定高塔原型的三维包围盒（严格落在 `Tier::Tower.spec().max_radius = 40` 内）。
pub fn tower_bounds(site_id: u64, arch: TowerArchetype, anchor: [i64; 3]) -> [[i64; 3]; 2] {
    let p = TowerParams::from_site_id(site_id, arch);
    let [ax, ay, az] = anchor;
    let (hx, hz, below_y, above_y) = match arch {
        TowerArchetype::CantileverBeacon => (7, 7, 14, i64::from(p.main_h) + 3),
        TowerArchetype::SpiralObservatory => (7, 7, 14, i64::from(p.main_h) + 2),
        TowerArchetype::CanyonViaduct => {
            let span_reach = i64::from(p.half_span) + 4;
            if p.along_z {
                (4, span_reach, 24, i64::from(p.main_h) + 2)
            } else {
                (span_reach, 4, 24, i64::from(p.main_h) + 2)
            }
        }
        TowerArchetype::GeothermalSpire => (6, 6, 14, i64::from(p.main_h) + 2),
        TowerArchetype::ChainSkywatch => {
            let hover = skywatch::clamped_hover(ay, p.main_h);
            (16, 16, 20, hover + 21)
        }
    };
    [
        [ax - hx, (ay - below_y).max(2), az - hz],
        [ax + hx, (ay + above_y).min(248), az + hz],
    ]
}

/// 高塔风化档位：保证主体剪影与可攀爬性，限定在 `LivedIn` / `Weathered` 间选取。
pub fn tower_age_profile(site_id: u64) -> AgeProfile {
    if below(site_id ^ 0xA55A, 2) == 0 {
        AgeProfile::LivedIn
    } else {
        AgeProfile::Weathered
    }
}
