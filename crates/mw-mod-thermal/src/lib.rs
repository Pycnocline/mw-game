//! 锅炉、汽轮机、燃料与可再生发电接线模块。
//!
//! 仅依赖 `mw-runtime` 与 `mw-thermal`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 托管锅炉升温产汽、汽轮机耗汽发电与转子磨损、风光可再生发电积分、`ThermalGenerated` 事件发布、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commands;
mod model;
mod system;

use mw_runtime::{BuildError, Builder, Module};

pub use mw_thermal::{TurbineLimit, Wind};
pub use system::{BoilerView, ThermalGenerated, ThermalSnapshot, ThermalSystem, TurbineView};

/// 热能与可再生发电模块共用的稳定标识。
pub const THERMAL_ID: &str = "base:thermal";

/// 将锅炉、汽轮机与风光可再生发电接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct ThermalModule;

impl Module for ThermalModule {
    fn id(&self) -> &'static str {
        THERMAL_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(ThermalSystem::empty())
    }
}
