//! 铭刻附魔纯规则库：词条目录、词条共鸣、环境共鸣阵扫描、确定性三路线预览、
//! 融合/拓印/祛魔计划校验、`ench.v1` 二进制编解码与只读外部加值钩子。
//!
//! 约束：零项目依赖、零外部依赖，纯整数与千分比定点数运算；
//! 不依赖浮点、墙钟、线程或玩法包（与魔法谐质超限正交解耦）。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod catalog;
pub mod codec;
mod error;
mod hooks;
pub mod modifiers;
pub mod ops;
mod ops_disenchant;
pub mod resonance;
pub mod rng;
pub mod synergy;
pub mod types;

pub use catalog::{
    base_xp_value, curse_count, find_enchant, is_curse, regular_count, EnchantDef, CATALOG,
};
pub use codec::{decode_ench, encode_ench};
pub use modifiers::{
    apply_external_bonuses, fortune_bonus_count, is_enchant_active, summarize_armor,
    summarize_tool, summarize_weapon, unbreaking_skips_wear, ArmorEnchantMod, EnchantView,
    ExternalBonuses, ToolEnchantMod, WeaponEnchantMod, RESUME_AT_PERMILLE, SUSPEND_BELOW_PERMILLE,
};
pub use ops::{
    base_capacity, cost_extract_scroll, cost_imprint, cost_inscribe, cost_purify_curse,
    cost_reroll, cost_transfer, cost_upgrade, effective_capacity, plan_cleanse, plan_extract,
    plan_imprint, plan_inscribe, plan_transfer, plan_upgrade, refund_cleanse, used_capacity,
    validate_state, CleansePlan, ExtractPlan, ImprintPlan, InscribePlan, TransferPlan, UpgradePlan,
};
pub use resonance::{
    catalyst_info, normalize_block_base, scan_resonance, CatalystStat, ResonanceSummary, COUNT_CAP,
    SCAN_CELL_COUNT, SCAN_DY_MAX, SCAN_DY_MIN, SCAN_RADIUS_XZ,
};
pub use rng::{fnv1a64, generate_preview, PreviewSeed, RouteKind, RouteOffer, SplitMix64};
pub use synergy::{
    active_synergies, active_synergies_across, has_synergy, SynergyDef, SynergyId, SYNERGIES,
};
pub use types::{
    EnchantData, EnchantEntry, EnchantError, Lineage, MutexGroup, TargetKind, TargetMask,
    BASE_CAP_ARMOR, BASE_CAP_TOOL, ENCH_DATA_KEY, ENCH_VERSION, MAX_CURSE_ENTRIES, MAX_IMPRINTS,
    MAX_REGULAR_ENTRIES, MAX_VEIN_CHAIN,
};
