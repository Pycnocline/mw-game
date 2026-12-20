//! 玩家域接线模块（背包段）：两套背包、模式、选中格、权威位姿与个人重生点。
//!
//! 仅依赖 `mw-runtime` 与 `mw-items`，不依赖其他 `mw-mod-*`、宿主、客户端或图形。
//! 实现 `mw_runtime::action::Domain`：[`PlayerDomain::check`] 产出带 `Pin` 与守恒账的
//! `Checked`，`apply` 在 [`PlayerStage`] 上写绝对值，[`commit`] 对已核对的修订不可失败。
//! 背包点选、拖放、快速移动复用 `mw_items::transfer` 的纯函数。位移校验段待 `mw-player` 接入。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commit;
mod core;
mod craft_ops;
mod diff;
mod domain;
mod intent;
mod inv_ops;
mod ops;
mod palette_ops;
mod read;
mod rec;
mod section_ops;
mod stage;
mod system;

use mw_items::ItemRegistry;
use mw_runtime::{BuildError, Builder, Module};
use std::sync::Arc;

pub use crate::core::{Mode, PlayerCore, PlayersState, Pose, Respawn};
pub use commit::commit;
pub use domain::{scope, Plan, PlayerDomain};
pub use intent::{Intent, InvKind, InvOp, Op};
pub use read::PlayerRead;
pub use rec::StackRec;
pub use stage::PlayerStage;
pub use system::{PlayerSystem, PlayersSnapshot};

/// 玩家域模块与系统共用的稳定标识。
pub const PLAYER_ID: &str = "base:player";

/// 把玩家域系统接入世界底座的模块，持有本世界的物品表。
#[derive(Clone, Debug)]
pub struct PlayerModule {
    reg: Arc<ItemRegistry>,
}

impl PlayerModule {
    /// 使用给定物品表构造模块。
    pub fn new(reg: Arc<ItemRegistry>) -> Self {
        Self { reg }
    }
}

impl Module for PlayerModule {
    fn id(&self) -> &'static str {
        PLAYER_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(PlayerSystem::new(self.reg.clone()))
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "player",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["player"],
    domains: &[PLAYER_ID],
};
