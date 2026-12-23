//! 箱子与遗物箱领域：槽位、转移、清空与 `chests` v4 存档编码。
//!
//! 依赖 `mw-runtime`、`mw-items` 和 `mw-logistics` 的弃置和锁规则，不读地形：容器是否存在由编排层经意图传入。
//! 自 `client/play` 的箱子实现复制抽出，原实现暂时保留，切换由后续 PR 完成。
//! 熔炉段：同一张坐标表里带燃烧状态的四槽容器，见 [`Burn`]、[`Containers::encode_furnaces`]。
//!
//! - [`Containers`]：容器状态，实现只读视图 [`ContainersRead`]。
//! - [`ContainersDomain`]：实现 [`mw_runtime::action::Domain`]，意图见 [`Intent`]。
//! - [`crafter`]：自动合成器收到信号做一份的规则。
//! - [`dock`]：载具与站台的对接口，对上以后整批送货。
//! - [`hopper`]：漏斗的搬运规则，单机与服务端只经它搬运；宿主提供方块、槽位和归属。
//! - [`supply_stage`]：工程单位在工程仓里存取一次的差量；[`supply_stock`]、[`supply_take`]、[`supply_put`] 成批点料、取料和放料。
//! - [`ContainersStage`]：绝对写入的暂存差量，[`commit`] 对已核对的修订不可失败。
//! - [`Containers::encode`] / [`Containers::decode`]：`chests` v4 字节编码（不含熔炉）。
//! - [`Containers::encode_furnaces`] / [`Containers::decode_furnaces`]：`furnaces` v2 字节编码。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod changes;
mod chest;
mod convert;
pub mod crafter;
pub mod disposal;
pub mod dock;
mod domain;
mod furnace;
mod furnace_port;
mod furnace_save;
mod furnace_sim;
pub mod hopper;
pub use furnace_port::{FurnacePort, FurnaceRules, FurnaceSlots};
mod intent;
mod lock_codec;
mod locks;
mod ops;
mod plan_of;
pub use locks::{lock_slots, Access, Locks, LOCKS_STATE, MAX_PLAYERS};
mod save;
mod stage;
mod state;
mod supply;
mod view;
mod wire;

pub use changes::Seen;
pub use chest::{Chest, ChestStack, CHEST_SLOTS};
pub use convert::{
    deepen, drawer_spec, fit_large, large_room, pairs, route_slot, shown, shown_cap, DrawerSpec,
    Pairs, CONVERT_FLAG, DEPTH_KIT_ITEM, RATIO,
};
pub use domain::ContainersDomain;
pub use furnace::{
    fuel_burn_ms, Burn, FURNACE_FUEL_SLOT, FURNACE_INPUTS, FURNACE_OUTPUT_SLOT, FURNACE_SLOTS,
};
pub use furnace_save::FURNACES_VERSION;
pub use furnace_sim::step_furnace;
pub use intent::{Dir, Intent, Kind, Plan};
pub use save::VERSION;
pub use stage::{ContainersStage, Move, Slot, Write};
pub use state::{commit, Containers};
pub use supply::{supply_put, supply_stage, supply_stock, supply_take};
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
