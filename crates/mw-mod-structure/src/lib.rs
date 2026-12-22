//! 多方块结构识别与内容分片认领接线模块。
//!
//! 仅依赖 `mw-runtime`、`mw-structure`、`mw-world` 与 `mw-content`，
//! 不直接依赖 `mw-save` 或其他接线模块；对外通过事件 [`StructureChanged`]
//! 与只读快照 [`StructureSnapshot`] 协作。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod shard_adapter;
mod site;
mod system;
/// 按朝向列出蓝图的每一格，照着搭用。
pub use mw_structure::industry_structures_2::preview;
pub use mw_structure::power_plants::hall_cells;
pub use mw_structure::star_forge_blueprint::{
    star_forge_blueprint, star_forge_parts, Dock, STAR_FORGE_CORE, STAR_FORGE_DOCKS, STAR_FORGE_ID,
};
/// 识别结构用的蓝图。
pub use mw_structure::star_forge_rotors::{Rotor, STAR_FORGE_ROTORS};
pub use mw_structure::Blueprint;
pub use mw_structure::Slot;
pub use mw_structure::{Facing, PlanCell, Shape};
pub use site::{
    kiln_blueprint_json, kiln_bricks, smelter_blueprint, smelter_blueprint_parts, StructureSite,
    KILN_BLOCKS, MINI_KILN,
};

use mw_content::Shard;
use mw_runtime::{BuildError, Builder, Module};
use mw_world::{BlockDef, Registry as WorldRegistry};
use std::collections::BTreeSet;
use std::sync::Arc;

pub use shard_adapter::{register_shards, ShardClaims, STANDARD_KINDS};
pub use system::{StructureChanged, StructureSnapshot, StructureSystem};

/// 多方块结构模块与系统的稳定标识。
pub const STRUCTURE_ID: &str = "base:structure";

/// 将内容分片条目与多方块蓝图识别接入世界底座的模块。
pub struct StructureModule {
    blueprints: Vec<String>,
    blocks: Vec<String>,
    shards: Vec<Shard>,
}

impl StructureModule {
    /// 使用蓝图 JSON 列表、基础方块名列表与内容分片构造模块。
    pub fn new(blueprints: Vec<String>, blocks: Vec<String>, shards: Vec<Shard>) -> Self {
        Self {
            blueprints,
            blocks,
            shards,
        }
    }

    /// 构造独立的结构运行系统，便于复用相同蓝图与方块注册表。
    pub fn create_system(&self) -> Result<StructureSystem, BuildError> {
        let mut reg = WorldRegistry::new();
        let mut all_blocks: BTreeSet<String> = self.blocks.iter().cloned().collect();
        for shard in &self.shards {
            for entry in &shard.entries {
                if entry.kind == "block" {
                    all_blocks.insert(entry.id.clone());
                }
            }
        }
        for name in &all_blocks {
            if name != "base:air" {
                reg.register(BlockDef::solid(name, 0))
                    .map_err(BuildError::Invalid)?;
            }
        }
        let mut parsed = Vec::with_capacity(self.blueprints.len());
        for json in &self.blueprints {
            let bp =
                Blueprint::from_json(json, &reg).map_err(|e| BuildError::Invalid(e.to_string()))?;
            parsed.push(bp);
        }
        Ok(StructureSystem::new(Arc::new(reg), parsed))
    }
}

impl Module for StructureModule {
    fn id(&self) -> &'static str {
        STRUCTURE_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        if !self.blocks.is_empty() {
            let shard_blocks: BTreeSet<&str> = self
                .shards
                .iter()
                .flat_map(|s| s.entries.iter())
                .filter(|e| e.kind == "block")
                .map(|e| e.id.as_str())
                .collect();
            let extra: Vec<String> = self
                .blocks
                .iter()
                .filter(|id| !shard_blocks.contains(id.as_str()))
                .cloned()
                .collect();
            b.registry().kind("block");
            b.registry().ids("block", extra)?;
        }
        register_shards(b, &self.shards)?;
        b.system(self.create_system()?)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "structure",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["structure"],
    domains: &[STRUCTURE_ID],
};
