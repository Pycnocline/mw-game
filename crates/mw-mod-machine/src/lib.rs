//! 加工机器、熔炉与冷却架接线模块。
//!
//! remove_machine 回执为小端件数，原有范围用四字节，超过 u32 上限时扩展为八字节。
//! 仅依赖 `mw-runtime` 与规则库（`mw-machine`、`mw-power`、`mw-power-opt`、`mw-structure`、`mw-world`），
//! 不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；通过只读快照 `base:power` 订阅供电能力，
//! 并读取 `Stage::PreSim` 发出的 [`mw_structure::StructureChanged`] 事件。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod circuit;
mod cmd;
mod decode;
mod encode;
mod glow;
mod press_line_site;
mod rig_site;
mod steady;
mod system;
mod system_cmd;
mod system_state;
mod thermal_site;
pub use press_line_site::PressLineSite;
pub use rig_site::{RigKind, RigSite};
pub use thermal_site::ThermalSite;
mod types;
mod workshop;
mod workshop_wires;
/// 按工场装配顺序创建物品与配方表，供同一局的宿主和界面使用。
pub use mw_content::default_items;
pub use workshop::Workshop;

use mw_runtime::{BuildError, Builder, Module};
use std::collections::BTreeMap;

pub use system::MachineSystem;
pub use types::{AllocStrategy, FurnaceDiag, MachineDiag, MachineSnapshot, RackDiag, RecipeSpec};

/// 加工机器模块与系统共用的稳定标识。
pub const MACHINE_ID: &str = "base:machine";
/// 加工机器订阅的供电快照系统标识。
pub const POWER_SOURCE_ID: &str = "base:power";

/// 将加工机器、熔炉、冷却架与配方注册表接入世界底座的模块。
pub struct MachineModule {
    strategy: AllocStrategy,
    recipes: Vec<RecipeSpec>,
    wired: bool,
}

impl MachineModule {
    /// 以指定供电分配策略与简化配方列表构造加工模块。
    pub fn new(strategy: AllocStrategy, recipes: Vec<RecipeSpec>) -> Self {
        Self {
            strategy,
            recipes,
            wired: false,
        }
    }

    /// 全套世界只接受方块电网结算，断网时暂停用电设备。
    pub fn wired(mut self) -> Self {
        self.wired = true;
        self
    }
}

impl Module for MachineModule {
    fn id(&self) -> &'static str {
        MACHINE_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut by_id = BTreeMap::new();
        let mut recipe_names = Vec::with_capacity(self.recipes.len());
        for spec in &self.recipes {
            if spec.duration_ms == 0 || spec.name.is_empty() {
                return Err(BuildError::Invalid(format!(
                    "配方 {}（{}）参数非法",
                    spec.name, spec.id
                )));
            }
            if by_id.insert(spec.id, spec.clone()).is_some() {
                return Err(BuildError::Invalid(format!("重复配方编号 {}", spec.id)));
            }
            recipe_names.push(spec.name.clone());
        }
        // 既有一阶机组和冷却架由本模块提供，分片负责补充其余档位。
        b.registry().kind("block");
        b.registry().ids(
            "block",
            [
                "base:furnace",
                "base:press",
                "base:crusher",
                "base:lathe_t1",
                "base:wire_drawer_t1",
                "base:former_t1",
                "base:assembler",
                "base:cooler_t2",
                "base:electrolyzer_t1",
                "base:water_pump_t1",
            ]
            .map(String::from),
        )?;
        b.registry().kind("recipe");
        b.registry().ids("recipe", recipe_names)?;
        let mut system = MachineSystem::new(self.strategy, by_id);
        system.physical = self.wired.then_some(0);
        b.system(system)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "machine",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["machine"],
    domains: &[MACHINE_ID],
};
