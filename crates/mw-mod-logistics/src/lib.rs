//! 物流管网、箱罐与标签接线模块。
//!
//! 仅依赖 `mw-runtime`、`mw-logistics`、`mw-power` 与 `mw-world`，
//! 不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；通过确定性步进管理物品管、
//! 流体管、箱子、储罐与管道标签表的运行、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod cmd;
mod codec;
mod system;
mod types;

use mw_runtime::{BuildError, Builder, Module};

pub use system::LogisticsSystem;
pub use types::{ChestDiag, ItemCount, LogisticsSnapshot, TankDiag};

/// 物流模块与系统共用的稳定标识。
pub const LOGISTICS_ID: &str = "base:logistics";

/// 将箱罐、物品与流体传输线及管道标签接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct LogisticsModule;

impl Module for LogisticsModule {
    fn id(&self) -> &'static str {
        LOGISTICS_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(LogisticsSystem::empty())
    }
}
