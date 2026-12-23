//! 玩法包静态清单：每个新存档域在这里登记一行。

use crate::GENERATOR_ID;
use crate::{
    ALTAR_ID, ARM_ID, BREW_ID, CHARGER_ID, CORE_ID, DISTILL_ID, FURNACE_ID, GEAR_ID, MAGIC_ID,
    REACTOR_ID, RESEARCH_ID, STORE_ID, TABLE_ID,
};
use crate::{ENRICH_ID, SEWING_ID};

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "magic",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["magic"],
    domains: &[
        MAGIC_ID,
        STORE_ID,
        TABLE_ID,
        ALTAR_ID,
        ARM_ID,
        CORE_ID,
        REACTOR_ID,
        BREW_ID,
        DISTILL_ID,
        RESEARCH_ID,
        GEAR_ID,
        FURNACE_ID,
        GENERATOR_ID,
        CHARGER_ID,
        SEWING_ID,
        ENRICH_ID,
    ],
};
