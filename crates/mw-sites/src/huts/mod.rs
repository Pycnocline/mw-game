//! Tier 3 六类生态自适应小屋与前哨原型调度与归一化权重表。
//!
//! 所有原型共享 `Tier::Outpost`（`cell = 128`、`R_max = 16`、`min_dist = 72`）网格，
//! 通过纯整数折算权重 `p_eff = p_orig × (128 / cell_orig)²` 从生态合法候选池抽取。

mod canopy;
mod cold_arid;
mod kiln;
mod river_cliff;
pub mod waymarker;

use crate::compile::ChunkOp;
use crate::ir::Pass;
use crate::metrics::SiteMetrics;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use crate::weather::AgeProfile;
use mw_world::BlockId;
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};
use std::collections::BTreeSet;
pub use waymarker::{waymarker_in_cell, WaymarkerKind, WAYMARKER_CELL};

/// Tier 3 六个生态自适应小屋原型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum HutArchetype {
    /// 河湾高脚渔寮（`9×11×9`，`160/320‰`）。
    StiltFishery = 0,
    /// 悬崖采石斜棚（`8×6×7`，`160/280‰`）。
    QuarryLeanto = 1,
    /// 巨冠林间哨棚（`7×7×16`，`192/240‰`）。
    CanopyWatch = 2,
    /// 冻原半地穴穹顶窖屋（`9×9×7`，`192/300‰`）。
    TundraCellar = 3,
    /// 赤砂风塔蓄水舍（`9×9×12`，`192/280‰`）。
    WindcatcherCistern = 4,
    /// 废旧炭窑与冶炼营（`11×9×6`，`160/300‰`）。
    CharcoalKiln = 5,
}

/// 纯整数折算权重：`p_eff = p_orig × (128 / cell_orig)²`。
pub const fn p_eff_permille(p_orig: i64, cell_orig: i64) -> u64 {
    ((p_orig * 128 * 128) / (cell_orig * cell_orig)) as u64
}

/// 六类原型在 `cell = 128` 下的归一化权重常量表（下标与 `HutArchetype` 一致）。
pub const HUT_WEIGHTS: [u64; 6] = [
    p_eff_permille(160, 320),
    p_eff_permille(160, 280),
    p_eff_permille(192, 240),
    p_eff_permille(192, 300),
    p_eff_permille(192, 280),
    p_eff_permille(160, 300),
];

impl HutArchetype {
    /// 全部六类原型。
    pub const ALL: [Self; 6] = [
        Self::StiltFishery,
        Self::QuarryLeanto,
        Self::CanopyWatch,
        Self::TundraCellar,
        Self::WindcatcherCistern,
        Self::CharcoalKiln,
    ];

    /// 由 `u16` 编号解析原型。
    pub const fn from_u16(raw: u16) -> Option<Self> {
        match raw {
            0 => Some(Self::StiltFishery),
            1 => Some(Self::QuarryLeanto),
            2 => Some(Self::CanopyWatch),
            3 => Some(Self::TundraCellar),
            4 => Some(Self::WindcatcherCistern),
            5 => Some(Self::CharcoalKiln),
            _ => None,
        }
    }

    /// 稳定的字符串标识（用于日志与测试断言）。
    pub const fn id(self) -> &'static str {
        match self {
            Self::StiltFishery => "hut_stilt_fishery",
            Self::QuarryLeanto => "hut_quarry_leanto",
            Self::CanopyWatch => "hut_canopy_watch",
            Self::TundraCellar => "hut_tundra_cellar",
            Self::WindcatcherCistern => "hut_windcatcher_cistern",
            Self::CharcoalKiln => "hut_charcoal_kiln",
        }
    }

    /// 归一化权重。
    pub const fn weight(self) -> u64 {
        HUT_WEIGHTS[self as usize]
    }

    /// 是否允许室内/下部保留真实水源（Pass F 安全兜底跳过流体固化）。
    pub const fn allows_water(self) -> bool {
        matches!(self, Self::StiltFishery | Self::WindcatcherCistern)
    }

    /// 仅基于生态与高程/水域指标判定该原型是否允许生成。
    pub fn is_valid_for(self, m: &SiteMetrics) -> bool {
        match self {
            Self::StiltFishery => {
                matches!(
                    m.dominant_biome,
                    Biome::Riverbank | Biome::Wetland | Biome::Rainforest
                ) && m.mean_h >= SEA_LEVEL - 1
                    && m.mean_h <= SEA_LEVEL + 4
                    && m.water_permille >= 111
                    && m.water_permille <= 780
            }
            Self::QuarryLeanto => {
                matches!(
                    m.dominant_biome,
                    Biome::Highland | Biome::SnowRidge | Biome::GravelFlat | Biome::RedSand
                ) && m.water_permille <= 250
            }
            Self::CanopyWatch => {
                matches!(
                    m.dominant_biome,
                    Biome::Redwood | Biome::SteamForest | Biome::Rainforest | Biome::Taiga
                ) && m.water_permille <= 350
            }
            Self::TundraCellar => {
                matches!(
                    m.dominant_biome,
                    Biome::Tundra | Biome::SnowRidge | Biome::Taiga
                ) && m.water_permille <= 250
            }
            Self::WindcatcherCistern => {
                matches!(m.dominant_biome, Biome::RedSand | Biome::Scrub) && m.water_permille <= 200
            }
            Self::CharcoalKiln => {
                !matches!(m.dominant_biome, Biome::RedSand | Biome::SnowRidge)
                    && m.water_permille <= 350
            }
        }
    }

    /// 返回相对锚点的局部三维包围盒偏移 `(half_x, half_z, below_y, above_y)`（严格 `<= 16`）。
    pub const fn extents(self) -> (i64, i64, i64, i64) {
        match self {
            Self::StiltFishery => (5, 6, 8, 9),
            Self::QuarryLeanto => (5, 5, 9, 7),
            Self::CanopyWatch => (4, 4, 2, 16),
            Self::TundraCellar => (6, 6, 4, 5),
            Self::WindcatcherCistern => (5, 5, 4, 12),
            Self::CharcoalKiln => (6, 5, 2, 6),
        }
    }
}

/// 按归一化权重从当前生态合法候选池确定性抽选小屋原型。
pub fn select_hut_archetype(seed: i64, site_id: u64, m: &SiteMetrics) -> Option<HutArchetype> {
    let mut pool = Vec::with_capacity(6);
    let mut total = 0u64;
    for arch in HutArchetype::ALL {
        if arch.is_valid_for(m) {
            let bonus = match (arch, m.dominant_biome) {
                (
                    HutArchetype::CharcoalKiln,
                    Biome::Highland | Biome::BirchForest | Biome::GoldenWood | Biome::Grove,
                ) => 20,
                (HutArchetype::StiltFishery, Biome::Riverbank | Biome::Wetland) => 30,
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
            0x4855_5433,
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

/// 小屋默认风化档位：限定在 `LivedIn` / `Weathered` / 轻度 `Ruined` 间确定性选取。
pub fn hut_age_profile(site_id: u64) -> AgeProfile {
    match below(site_id ^ 0x5A3C, 3) {
        0 => AgeProfile::LivedIn,
        1 => AgeProfile::Weathered,
        _ => AgeProfile::Ruined,
    }
}

/// 构造小屋全部写入操作与需受风化保护的功能坐标集合。
pub struct HutOutput {
    /// 按绘制遍次排好的操作列表。
    pub ops: Vec<ChunkOp>,
    /// 受风化保护的设施/通道/水源/矿脉坐标。
    pub protected: BTreeSet<[i64; 3]>,
    /// 火源坐标（周围跳过积雪并可触发烟熏灼痕）。
    pub fires: Vec<[i64; 3]>,
}

impl HutOutput {
    fn new() -> Self {
        Self {
            ops: Vec::new(),
            protected: BTreeSet::new(),
            fires: Vec::new(),
        }
    }

    pub(crate) fn set(&mut self, pass: Pass, world: [i64; 3], block: BlockId, protect: bool) {
        if (1..255).contains(&world[1]) {
            self.ops.push(ChunkOp { pass, world, block });
            if protect {
                self.protected.insert(world);
            }
        }
    }

    pub(crate) fn fire(&mut self, world: [i64; 3], block: BlockId) {
        self.set(Pass::Fixtures, world, block, true);
        self.fires.push(world);
    }
}

/// 生成指定 Tier 3 小屋的完整确定性操作集合。
pub fn build_hut_ops(
    seed: i64,
    site: &PlannedSite,
    arch: HutArchetype,
    height: &dyn HeightSource,
    palette: &BlockPalette,
) -> HutOutput {
    let mut out = HutOutput::new();
    match arch {
        HutArchetype::StiltFishery => {
            river_cliff::build_stilt_fishery(seed, site, height, palette, &mut out)
        }
        HutArchetype::QuarryLeanto => {
            river_cliff::build_quarry_leanto(seed, site, height, palette, &mut out)
        }
        HutArchetype::CanopyWatch => {
            canopy::build_canopy_watch(seed, site, height, palette, &mut out)
        }
        HutArchetype::TundraCellar => {
            cold_arid::build_tundra_cellar(seed, site, height, palette, &mut out)
        }
        HutArchetype::WindcatcherCistern => {
            cold_arid::build_windcatcher_cistern(seed, site, height, palette, &mut out)
        }
        HutArchetype::CharcoalKiln => {
            kiln::build_charcoal_kiln(seed, site, height, palette, &mut out)
        }
    }
    out.ops
        .sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
    out
}
