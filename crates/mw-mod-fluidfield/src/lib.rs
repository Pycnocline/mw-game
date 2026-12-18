//! 地下流体田与恢复账本接线模块。
//!
//! 仅依赖 `mw-runtime` 与 `mw-fluidfield`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 管理流体田登记、开采衰减、停抽恢复、`FluidDrawn` 事件发布、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod system;

use mw_runtime::{BuildError, Builder, Module};

pub use mw_fluidfield::{FieldId, CYCLE_MS, FLOOR_PERCENT, RECOVER_MS};
pub use system::{FieldDiag, FluidDrawn, FluidFieldSnapshot, FluidFieldSystem};

/// 地下流体田模块与系统共用的稳定标识。
pub const FLUIDFIELD_ID: &str = "base:fluidfield";

/// 将地下流体田储量账本接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct FluidFieldModule;

impl Module for FluidFieldModule {
    fn id(&self) -> &'static str {
        FLUIDFIELD_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(FluidFieldSystem::empty())
    }
}
