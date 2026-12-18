//! 组装工具、背包扩容过滤与夜间暗度/泛光灯接线模块。
//!
//! 仅依赖 `mw-runtime`、`mw-gear` 与 `mw-wear`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 托管模块工具锻造/磨损/修复、背包扩容过滤吸附、泛光灯照明与功耗积分、`ToolEvent` 事件发布、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commands;
mod model;
mod system;

use mw_runtime::{BuildError, Builder, Module};

pub use model::{BagView, GearSnapshot, LampView, ToolEvent, ToolView};
pub use mw_gear::Shape;
pub use mw_wear::{BagTier, Darkness, Dir};
pub use system::GearSystem;

/// 装备、背包与照明模块共用的稳定标识。
pub const GEAR_ID: &str = "base:gear";

/// 将组装工具、扩展背包与夜间照明数值接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct GearModule;

impl Module for GearModule {
    fn id(&self) -> &'static str {
        GEAR_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(GearSystem::empty())
    }
}
