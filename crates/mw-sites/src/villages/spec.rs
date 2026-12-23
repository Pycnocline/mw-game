//! Tier 1A 五个活态村庄原型的定义、归一化权重、生态门控与包围盒规格。

use crate::metrics::SiteMetrics;
use crate::weather::AgeProfile;
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::terrain::SEA_LEVEL;

/// Tier 1A 五个活态村庄原型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum VillageArchetype {
    /// 梯田山地村落（挡土石墙 + 折返石阶 + 半圆钟亭）。
    TerracedHamlet = 0,
    /// 河湾栈桥集镇（弧形栈道 + 跨河木拱桥 + 船坞 + 双层渡口亭）。
    RiverBoardwalk = 1,
    /// 绿洲环井集市（开凿绿洲水环 + 彩布遮荫巷 + 蓄水塔）。
    OasisRingwell = 2,
    /// 冻原半地穴聚炉营（避风短道 + 半地穴拱屋 + 石围聚炉）。
    TundraHearthcamp = 3,
    /// 峭壁悬廊石村（人工夯筑挡土崖壁 + 多层悬廊 + 垂直梯井 + 悬边钟楼）。
    CliffGallery = 4,
}

/// 五类村庄在 `cell = 512` 下的归一化权重表（总计 `700‰`，与旧小村量级一致）。
pub const VILLAGE_WEIGHTS: [u64; 5] = [160, 160, 130, 125, 125];

impl VillageArchetype {
    /// 全部五类村庄原型。
    pub const ALL: [Self; 5] = [
        Self::TerracedHamlet,
        Self::RiverBoardwalk,
        Self::OasisRingwell,
        Self::TundraHearthcamp,
        Self::CliffGallery,
    ];

    /// 由 `u16` 编号解析村庄原型。
    pub const fn from_u16(raw: u16) -> Option<Self> {
        match raw {
            0 => Some(Self::TerracedHamlet),
            1 => Some(Self::RiverBoardwalk),
            2 => Some(Self::OasisRingwell),
            3 => Some(Self::TundraHearthcamp),
            4 => Some(Self::CliffGallery),
            _ => None,
        }
    }

    /// 稳定的字符串标识（用于日志与测试断言）。
    pub const fn id(self) -> &'static str {
        match self {
            Self::TerracedHamlet => "village_terraced_hamlet",
            Self::RiverBoardwalk => "village_river_boardwalk",
            Self::OasisRingwell => "village_oasis_ringwell",
            Self::TundraHearthcamp => "village_tundra_hearthcamp",
            Self::CliffGallery => "village_cliff_gallery",
        }
    }

    /// 归一化权重。
    pub const fn weight(self) -> u64 {
        VILLAGE_WEIGHTS[self as usize]
    }

    /// 活态村庄均含农圃水沟/水池/河道，Pass F 不应固化真实水源。
    pub const fn allows_water(self) -> bool {
        true
    }

    /// 基于生态、高程、水域与坡度判定该原型是否允许在此单元生成。
    pub fn is_valid_for(self, m: &SiteMetrics) -> bool {
        match self {
            Self::TerracedHamlet => {
                matches!(
                    m.dominant_biome,
                    Biome::Highland | Biome::LavenderHills | Biome::GoldenWood | Biome::BirchForest
                ) && m.water_permille <= 250
                    && m.relief <= 20
                    && m.mean_h > SEA_LEVEL
            }
            Self::RiverBoardwalk => {
                matches!(
                    m.dominant_biome,
                    Biome::Riverbank | Biome::Meadow | Biome::FlowerPlain | Biome::Grove
                ) && m.water_permille <= 350
                    && m.mean_h >= SEA_LEVEL
            }
            Self::OasisRingwell => {
                matches!(
                    m.dominant_biome,
                    Biome::Scrub | Biome::RedSand | Biome::GravelFlat
                ) && m.water_permille <= 250
                    && m.mean_h > SEA_LEVEL
            }
            Self::TundraHearthcamp => {
                matches!(
                    m.dominant_biome,
                    Biome::Tundra | Biome::Taiga | Biome::SnowRidge
                ) && m.water_permille <= 250
                    && m.mean_h > SEA_LEVEL
            }
            Self::CliffGallery => {
                matches!(
                    m.dominant_biome,
                    Biome::Highland | Biome::SnowRidge | Biome::RedSand | Biome::Rainforest
                ) && m.water_permille <= 250
                    && m.relief <= 26
                    && m.mean_h >= SEA_LEVEL + 2
            }
        }
    }
}

/// 按生态合法候选池与地形偏好加权，确定性抽选村庄原型。
pub fn select_village_archetype(
    seed: i64,
    site_id: u64,
    m: &SiteMetrics,
) -> Option<VillageArchetype> {
    let mut pool = Vec::with_capacity(5);
    let mut total = 0u64;
    for arch in VillageArchetype::ALL {
        if arch.is_valid_for(m) {
            let bonus = match arch {
                VillageArchetype::TerracedHamlet if (6..=14).contains(&m.relief) => 60,
                VillageArchetype::RiverBoardwalk
                    if m.shoreline_dir.is_some() || m.mean_h <= SEA_LEVEL + 6 =>
                {
                    60
                }
                VillageArchetype::OasisRingwell if m.water_permille == 0 => 40,
                VillageArchetype::TundraHearthcamp if m.water_permille <= 111 => 40,
                VillageArchetype::CliffGallery if m.relief >= 10 => 80,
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
            0x5649_4C4C,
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

/// 计算指定村庄原型的三维包围盒（严格控制在 `Tier::Village.spec().max_radius = 64` 内）。
pub fn village_bounds(arch: VillageArchetype, anchor: [i64; 3]) -> [[i64; 3]; 2] {
    let (hx, hz, below_y, above_y) = match arch {
        VillageArchetype::TerracedHamlet => (38, 38, 14, 22),
        VillageArchetype::RiverBoardwalk => (42, 42, 14, 22),
        VillageArchetype::OasisRingwell => (36, 36, 12, 20),
        VillageArchetype::TundraHearthcamp => (34, 34, 12, 18),
        VillageArchetype::CliffGallery => (38, 38, 18, 28),
    };
    let [ax, ay, az] = anchor;
    [
        [ax - hx, (ay - below_y).max(2), az - hz],
        [ax + hx, (ay + above_y).min(248), az + hz],
    ]
}

/// 在用活态村庄风化档位：严格限定在 `Intact` / `LivedIn`，严禁出现 `Ruined`。
pub fn village_age_profile(site_id: u64) -> AgeProfile {
    if below(site_id ^ 0x7649, 2) == 0 {
        AgeProfile::Intact
    } else {
        AgeProfile::LivedIn
    }
}
