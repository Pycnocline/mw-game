//! 世界掉落物物理、合并与拾取接线模块。
//!
//! 仅依赖 `mw-runtime` 与 `mw-drops`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 管理掉落物生成与撒落、重力沉降与同种堆叠合并、玩家靠近拾取、`DropCollected` 事件发布、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commands;
mod state;
mod system;
mod terrain;

use mw_runtime::{BuildError, Builder, Module};

pub use mw_drops::{Field, ItemDrop};
pub use system::{DropCollected, DropView, DropsSnapshot, DropsSystem};

/// 世界掉落物模块与系统共用的稳定标识。
pub const DROPS_ID: &str = "base:drops";

/// 将世界掉落物物理、合并与拾取系统接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct DropsModule;

impl Module for DropsModule {
    fn id(&self) -> &'static str {
        DROPS_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.registry().kind("entity");
        b.registry().ids("entity", ["base:item_drop".into()])?;
        b.system(DropsSystem::empty())
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "drops",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["drops"],
    domains: &[DROPS_ID],
};
