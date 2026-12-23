//! 沙盒区块与工厂之间的机器端点、管网扫描、标签和箱罐存储。
mod buffers;
mod chest_access;
pub(crate) mod chest_kinds;
mod conduits;
mod conduits_save;
pub(crate) mod containers;
mod containers_access;
mod containers_save;
mod conveyor;
mod covers;
mod endpoint;
mod feeder;
mod fluid_pipes;
mod inline;
mod intact;
mod moves;
mod nets;
mod pipes;
#[cfg(test)]
mod rescan_tests;
pub(crate) mod tanks;
mod tanks_save;
mod track;
mod transit;

pub use buffers::Buffers;
pub use conduits::{Conduits, LabelerAction};
pub use containers::{ChestAccess, Containers, DeviceOpen, CHEST_SLOTS};
pub use conveyor::Conveyor;
pub use covers::{
    CoverCfg, CoverError, CoverLinks, Covers, FaceKey, MeterMode, SignalSource, FACES,
    METER_INTERVAL_MS, WHITELIST_MAX,
};
pub use endpoint::{open_device, open_store};
pub use feeder::{Feeders, FEEDER_PERIOD_MS};
pub use fluid_pipes::FluidPipes;
pub use inline::{
    Inline, InlineCfg, InlineKind, RecipeInputs, INLINE_INTERVAL_MS, REGULATOR_INTERVAL_MS,
};
pub use moves::Moves;
/// 调度网的模块与扩位件规则，设置调度节点时用。
pub use mw_pathfind::logistics_routed_pipes::Module;
pub use mw_pathfind::logistics_routed_pipes_later::{
    Failure, Plug, WideNode, BASE_SLOTS, SLOT_KITS_MAX,
};
pub use nets::Scope;
pub use pipes::{
    CargoPlace, FilterError, NodeCargo, Pipes, RouteError, RouteReport, ENTRY_SLOT, MAX_EXITS,
    MAX_ITEMS, MAX_ORDERS, ROUTE_INTERVAL_MS,
};
/// 传输节点最多装的提速件数。
pub const MAX_KITS: u8 = mw_logistics::logistics_transfer_nodes::BOOST_MAX;
pub use tanks::{Cell, Tanks, COLUMN_MAX};
