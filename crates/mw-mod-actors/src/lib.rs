//! 基础生物域接线模块：编号、名称映射、位姿、停放桶、移动余数与推进时刻。
//!
//! 仅依赖 `mw-runtime`，复用其导出的 `ActorBook`，不依赖客户端、网络或其他 `mw-mod-*`。
//! 实现 `mw_runtime::action::Domain`：[`ActorsDomain::check`] 只做廉价核对并给出 `Pin`
//! （`Despawn` 钉实体，其余钉整个域），账恒为空；`apply` 在 [`ActorsStage`] 上写台账与时钟
//! 的绝对值，[`commit`] 对已核对的修订不可失败，并把生命周期事件入队，由系统下一刻发出。
//! 玩法包只能经命令生成或移除生物；[`ActorsSnapshot`] 是联机发布方的只读快照。
//!
//! 存档：[`encode_group`] 与 [`decode_group`] 与单机 v1 的 `actors`、`actor_names`、
//! `actor_clock` 三个域逐字节一致；系统存档 `base:actors` v1 把三者按序合并。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod commit;
mod domain;
mod event;
mod intent;
mod ops;
mod read;
mod save;
mod stage;
mod state;
mod system;

#[cfg(test)]
mod tests;

use mw_runtime::{ActorSpec, BuildError, Builder, Module};

pub use commit::commit;
pub use domain::{entity, whole, ActorsDomain};
pub use event::ActorEvent;
pub use intent::{Intent, Op};
pub use read::ActorsRead;
pub use save::{decode_group, encode_group};
pub use stage::ActorsStage;
pub use state::ActorsState;
pub use system::{ActorSlice, ActorsSnapshot, ActorsSystem};

/// 生物域模块与系统共用的稳定标识。
pub const ACTORS_ID: &str = "base:actors";

/// 把生物域系统接入世界底座的模块，持有本世界的种类登记。
#[derive(Clone, Debug)]
pub struct ActorsModule {
    seed: u64,
    kinds: Vec<(String, ActorSpec)>,
}

impl ActorsModule {
    /// 以世界种子与种类登记构造。
    pub fn new(seed: u64, kinds: Vec<(String, ActorSpec)>) -> Self {
        Self { seed, kinds }
    }
}

impl Module for ActorsModule {
    fn id(&self) -> &'static str {
        ACTORS_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let kinds: Vec<(&str, ActorSpec)> =
            self.kinds.iter().map(|(n, s)| (n.as_str(), *s)).collect();
        let state = ActorsState::new(self.seed, &kinds).map_err(BuildError::Invalid)?;
        b.system(ActorsSystem::new(state))
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "actors",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["actors"],
    domains: &[ACTORS_ID],
};
