//! 体征域：每个玩家的生命、氧气、死亡序号与自然回复计时。
//!
//! 仅依赖 `mw-runtime` 与 `mw-vitals`，不依赖其他 `mw-mod-*`、宿主、客户端或图形。
//! 规则全部来自 `mw-vitals`；本包负责状态表、修订、绝对写入的暂存差量、不可失败的提交
//! 与 `base:vitals` v1 存档编码。语义自 `client/play/src/life.rs` 复制，客户端暂不切换。
//!
//! - [`VitalsDomain`]：实现 [`mw_runtime::action::Domain`]，意图见 [`Intent`] 与 [`Op`]。
//! - [`VitalsStage`] 与 [`commit`]：对已核对的修订不可失败。
//! - [`VitalsSystem`] 与 [`VitalsModule`]：接入世界底座，状态只经 `command_as` 提交。
//! - [`parse_legacy`]：读入旧 `vitals.txt`。
//!
//! 时间推进 [`Op::Tick`] 把游戏毫秒切成固定 [`STEP_MS`] 的步长，余数留到下一次，所以
//! 一次大步与任意切分的小步结果相同（环境不变时）。创造模式免伤由 [`Op::SetCreative`]
//! 写进状态，死亡事件由 [`Outcome::death`] 与 [`VitalsRec::death_seq`] 给出。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod domain;
mod intent;
mod legacy;
mod rec;
mod run;
mod stage;
mod state;
mod system;
mod view;

use mw_runtime::{BuildError, Builder, Module};

pub use domain::{scope, VitalsDomain};
pub use intent::{Death, Intent, Op, Outcome, Plan};
pub use legacy::{parse_legacy, Legacy};
pub use mw_vitals::{DamageSource, Hit, Surroundings, VitalsConfig};
pub use rec::VitalsRec;
pub use run::{MAX_TICK_MS, STEP_MS};
pub use stage::VitalsStage;
pub use state::{commit, VitalsState};
pub use system::{VitalsSnapshot, VitalsSystem};
pub use view::VitalsRead;

/// 体征域模块与系统共用的稳定标识。
pub const VITALS_ID: &str = "base:vitals";

/// 把体征域系统接入世界底座的模块，持有本世界的体征配置。
#[derive(Clone, Debug)]
pub struct VitalsModule {
    cfg: VitalsConfig,
}

impl VitalsModule {
    /// 使用给定配置构造模块。
    pub fn new(cfg: VitalsConfig) -> Self {
        Self { cfg }
    }
}

impl Default for VitalsModule {
    fn default() -> Self {
        Self::new(VitalsConfig::default())
    }
}

impl Module for VitalsModule {
    fn id(&self) -> &'static str {
        VITALS_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(VitalsSystem::new(self.cfg.clone()))
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "vitals",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["vitals"],
    domains: &[VITALS_ID],
};
