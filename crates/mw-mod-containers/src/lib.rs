//! 箱子与遗物箱领域：槽位、转移、清空与 `chests` v3 存档编码。
//!
//! 仅依赖 `mw-runtime` 与 `mw-items`，不读地形：容器是否存在由编排层经意图传入。
//! 自 `client/play` 的箱子实现复制抽出，原实现暂时保留，切换由后续 PR 完成。
//! 熔炉不在本包范围内。
//!
//! - [`Containers`]：容器状态，实现只读视图 [`ContainersRead`]。
//! - [`ContainersDomain`]：实现 [`mw_runtime::action::Domain`]，意图见 [`Intent`]。
//! - [`ContainersStage`]：绝对写入的暂存差量，[`commit`] 对已核对的修订不可失败。
//! - [`Containers::encode`] / [`Containers::decode`]：`chests` v3 字节编码。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod chest;
mod domain;
mod intent;
mod ops;
mod save;
mod stage;
mod state;
mod view;
mod wire;

pub use chest::{Chest, ChestStack, CHEST_SLOTS};
pub use domain::ContainersDomain;
pub use intent::{Dir, Intent, Kind, Plan};
pub use stage::{ContainersStage, Slot, Write};
pub use state::{commit, Containers};
pub use view::ContainersRead;

/// 域名，与存档里的箱子域一致。
pub const CONTAINERS_ID: &str = "base:chests";

/// 单个容器的格数上限，与存档编码一致。
pub const MAX_SLOTS: u32 = 1024;

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "containers",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["containers"],
    domains: &[CONTAINERS_ID],
};
