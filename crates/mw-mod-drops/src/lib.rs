//! 世界掉落物物理、合并与拾取接线模块。
//!
//! 仅依赖 `mw-runtime`、`mw-drops` 与 `mw-items`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 管理掉落物生成与撒落、重力沉降与同种堆叠合并、拾取、`DropCollected` 事件发布、只读快照与二进制持久化。
//!
//! v2 接口（动作契约 B4）：
//! - [`DropsDomain`] 实现 `mw_runtime::action::Domain`，意图见 [`Intent`]：`Spawn`、`Scatter`、`Take { id, max }`。
//!   拾取按掉落编号，不再按坐标半径吞食；距离与背包容量由编排层核对。
//! - [`DropsRead`] 是宿主实现的只读视图，物品以稳定键加完整附加数据表示；[`DropsStage`] 是绝对写入的差量，
//!   [`commit`] 对已核对的修订不可失败。
//! - 地形与水流由宿主经 [`DropsSystem::with_field`] 提供，堆叠上限取自 [`DropsSystem::with_items`] 接入的物品表。
//! - 接入物品表的系统存 `base:drops` v2（稳定键），也能读 v1；未接入时行为与字节同旧版。
//! - 旧文本命令 `spawn/scatter/collect` 保留，待单机切换完成后删除。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod codec_keyed;
mod commands;
mod commit;
mod domain;
mod intent;
mod items;
mod motion;
mod snapshot;
mod space;
mod stage;
mod state;
mod system;
mod terrain;
mod view;
mod wire;

use mw_runtime::{BuildError, Builder, Module};

pub use commit::commit;
pub use domain::DropsDomain;
pub use intent::{Intent, Plan};
pub use motion::SimGate;
pub use mw_drops::{
    corotating_tangent_vel, enter_from_outer_vel, outside_vehicle_bounds, release_to_outer_vel,
    DropEnv, DropLocation, Field, FrameSample, ItemDrop, MaterialDef, MaterialId,
    MaterialPairOverride, DEFAULT_DIM, DEFAULT_DROP_MATERIAL, DEFAULT_FRAME,
    DEFAULT_SURFACE_MATERIAL, VEHICLE_LEAVE_ABOVE,
};
pub use snapshot::{DropCollected, DropView, DropsSnapshot};
pub use space::{HostDrops, SpaceResolver};
pub use stage::{DropsStage, Spawned};
pub use system::DropsSystem;
pub use view::{DropStack, DropsRead};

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
        install(b, DropsSystem::empty())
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

/// 仅在旧档首次由独立宿主接管时使用，保留原有堆号、下一编号、年龄和拾取冷却。
pub struct ImportedDrops(pub Vec<u8>);
impl Module for ImportedDrops {
    fn id(&self) -> &'static str {
        DROPS_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut drops = DropsSystem::empty();
        drops.load_legacy(&self.0).map_err(BuildError::Invalid)?;
        install(b, drops)
    }
}
/// 需要在世界刻之间定时采样的宿主用的掉落域。物理统一为有理 120 Hz，支持接管旧档。
pub struct FixedDrops(pub Option<Vec<u8>>);

impl Module for FixedDrops {
    fn id(&self) -> &'static str {
        DROPS_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut drops = DropsSystem::empty();
        drops.fixed = true;
        if let Some(bytes) = &self.0 {
            drops.load_legacy(bytes).map_err(BuildError::Invalid)?;
        }
        install(b, drops)
    }
}

pub(crate) fn install(b: &mut Builder, drops: DropsSystem) -> Result<(), BuildError> {
    b.registry().kind("entity");
    b.registry().ids("entity", ["base:item_drop".into()])?;
    b.system(drops)
}
