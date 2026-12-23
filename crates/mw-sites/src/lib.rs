//! 区块顺序无关的两阶段世界结构生成核心包。
//!
//! 阶段一（[`plan`] / [`sieve`]）以纯整数分层网格与无环两轮筛除计算宏观站点；
//! 阶段二（[`ir`] / [`cache`] / [`stage`]）将站点编译为按 `16×16×16` 区块分桶的紧凑原语，
//! 在 `SiteStage` 中按固定 6 遍顺序栅格化；[`vista`] 提供零区块加载的远景轮廓查询。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod cache;
pub mod compile;
pub mod foundation;
pub mod grammar;
pub mod grammar_ops;
pub mod hut_mats;
pub mod huts;
pub mod ir;
pub mod loot_huts;
pub mod loot_towers;
pub mod metrics;
pub mod palette;
pub mod plan;
pub mod sieve;
pub mod smoke;
pub mod stage;
pub mod themes;
pub mod tower_mats;
pub mod towers;
pub mod vista;
pub mod water_adapt;
pub mod weather;
pub mod weather_mats;

pub use cache::{RegionPlan, SiteCache, COMPILED_PER_GEN, MACRO_PER_GEN, REGION_SIZE};
pub use foundation::{
    bridge_ops, build_dock_ops, build_entrance_throat, build_foundation_ops, footprint_relief,
    near_fire, BridgeLayout, BridgeSpec, CarveVolume, FoundationPolicy, DOCK_DECK_Y,
    NAVIGABLE_SOFFIT_Y,
};
pub use grammar::{
    arch_curve_y, arch_height, compile_all_pieces, isqrt_i64, rasterize_piece, ring_points,
    spiral_stair_steps, Rect2, RoofStyle, ShapeGrammar,
};
pub use hut_mats::HutMats;
pub use huts::{
    build_hut_ops, hut_age_profile, p_eff_permille, select_hut_archetype, waymarker_in_cell,
    HutArchetype, HutOutput, WaymarkerKind, HUT_WEIGHTS, WAYMARKER_CELL,
};
pub use ir::{
    compile_site_pieces, smoke_pieces, Axis2, ChunkOp, CompiledSite, FixtureKind, Pass, Piece, Rot4,
};
pub use loot_huts::{
    hut_chest_loot, LootEntry, CHEST_CANOPY_SUPPLY, CHEST_FISHERY_MAIN, CHEST_FISHERY_SUNKEN,
    CHEST_KILN_FUEL, CHEST_QUARRY_ORE, CHEST_TUNDRA_LARDER, CHEST_WINDCATCHER_WATER,
};
pub use loot_towers::{
    tower_chest_loot, CHEST_BEACON_SUPPLY, CHEST_GEOTHERMAL_CACHE, CHEST_OBS_ARCHIVE,
    CHEST_SKYWATCH_TOP_A, CHEST_SKYWATCH_TOP_B, CHEST_VIADUCT_HANGING,
};
pub use palette::{
    BiomeTheme, BlockPalette, LateCavePalette, MatToken, SignalPalette, EXTRA_BLOCKS,
    UNBREAKABLE_CONTRACT_BLOCKS,
};
pub use plan::{
    candidate_in_cell, sample_metrics, Dir4, ExclusionSet, SiteCandidate, SiteMetrics, Tier,
    TierSpec, DEFAULT_PAD, KEEP_CLEAR, OVERRIDE_PAD, SITE_VERSION, SNOW_LINE, TIER_SPECS,
    TOWER_VILLAGE_MIN_DIST,
};
pub use sieve::{dist_sq_i128, site_in_cell, sites_in_padded_rect, PlanCtx, PlannedSite, Rank};
pub use stage::SiteStage;
pub use tower_mats::{TowerMats, TOWER_EXTRA_BLOCKS};
pub use towers::{
    build_tower_ops, select_tower_archetype, tower_age_profile, tower_bounds, tower_p_eff_permille,
    TowerArchetype, TowerOutput, TowerParams, SKYWATCH_MIN_RADIUS, TOWER_WEIGHTS,
};
pub use vista::{sites_in_rect, CoarseBox, SiteSummary};
pub use weather::{apply_safety_to_chunk, weather_ops, AgeProfile, WeatherCtx, WeatherMats};

use mw_world::BlockId;
use mw_worldgen::WorldGen;

/// 新一代两阶段结构生成预设名称。
pub const FRONTIER_PRESET: &str = "frontier";

/// 将 `SiteStage` 挂载到 `"frontier"` 预设生成器上（使用空排除集）。
///
/// 挂载位置严格位于 `"specialty"` 之后、`"support"` 之前；非 `"frontier"` 预设原样返回。
pub fn dress_frontier(
    gen: WorldGen,
    preset: &str,
    lookup: impl Fn(&str) -> Option<BlockId>,
) -> WorldGen {
    dress_frontier_with(gen, preset, ExclusionSet::empty(), lookup)
}

/// 将带显式排除集（如出生点保护圈、特产保底 `Override` 与保留矩形）的 `SiteStage`
/// 挂载到 `"frontier"` 预设生成器上；非 `"frontier"` 预设原样返回。
pub fn dress_frontier_with(
    mut gen: WorldGen,
    preset: &str,
    exclusions: ExclusionSet,
    lookup: impl Fn(&str) -> Option<BlockId>,
) -> WorldGen {
    if preset == FRONTIER_PRESET {
        let palette = BlockPalette::from_lookup(&gen.palette, lookup);
        gen.insert_after("specialty", Box::new(SiteStage::new(palette, exclusions)));
    }
    gen
}
