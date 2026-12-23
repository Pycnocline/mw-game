//! Processing machines as block entities: recipes, batches, progress and a plant
//! driver that schedules them against an `mw-power` grid.
//!
//! A machine never queries the world for blocks. Callers give it a power port (a grid
//! node) and move items through the [`ItemIo`] trait, so the voxel world, logistics
//! and GUI layers can each hold it through the small trait they need.
//!
//! # Saving
//!
//! [`MachinesSave`] and [`PowerSave`] implement `mw_save::Persist`. They write
//! machine stock, orders and running batches (items by name through
//! [`ItemNames`]) and generator fuel and storage charge, each by block position.
//! Saved state is parked until the block at that position appears, so loading a
//! save before the world's chunks arrive works.
//!
//! # Boundaries
//!
//! The content registrars also use `mw-sandbox` and `mw-items`.
//! Simulation depends on `mw-power` (grid), `mw-world` (blocks), `mw-save` (only its
//! `Persist` trait and byte helpers) and `mw-logistics` (only its
//! [`mw_logistics::store::ItemStore`] trait and link types); none of them depends
//! back. [`MachineFace`] is the single adapter between machines and item lines:
//! [`Factory::machine_face`] hands out a handle for a plant machine, and
//! [`Factory::add_item_link`] / [`Factory::add_fluid_link`] run lines on the same
//! clock as the grid and the machines.
//!
//! [`orders`] is the separate finite order line (orders, delivery times, replay
//! checkpoints) that used to be the `mw-factory` crate. It shares no state with
//! the plant and depends only on `mw-core`, `serde` and `serde_json`.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

mod batches;
mod bodies;
mod bulk;
mod cables;
mod cooling;
mod diagnosis;
mod dismantle;
mod entities;
mod face_mode;
mod faces;
mod factory;
mod fluid_codec;
mod fuel_feed;
mod furnace;
mod furnace_handle;
mod furnace_state;
mod gate;
mod glow;
mod haul;
pub mod industry_chemistry;
pub mod industry_chemistry_later;
pub mod industry_cls_machine_later;
pub mod industry_materials_1;
pub mod industry_materials_2;
pub mod industry_materials_3;
pub mod industry_materials_4;
pub mod industry_materials_5;
pub mod industry_materials_6;
pub mod industry_materials_7;
pub mod industry_materials_8;
pub mod industry_misc;
pub mod industry_misc_later;
pub mod industry_ore;
pub mod industry_ore_later;
mod inventory;
mod machine;
pub mod machine_blocks;
pub mod machine_bodies;
mod machine_eq;
mod machine_fluids;
mod machine_heat;
mod machine_shapes;
mod motors;
pub mod orders;
mod payload;
mod persist;
mod persist_line;
mod persist_paged;
mod persist_power;
mod persist_remote;
mod plant;
mod power_blocks;
mod power_view;
pub mod press_line;
mod probe;
mod recipe;
mod remote;
pub mod solar;
mod state;
mod turn;
mod view;
pub mod wind;
mod world_input;

pub use cables::{
    BusBlock, CableKind, CableMap, GridHealth, Network, DOCK_CAPACITY, MAX_SPAN, REMOTE_CAPACITY,
    REMOTE_UPKEEP, TIER_CAPACITY,
};
pub use cooling::{Cooler, CoolerSpec, CoolingRack, CoolingRackState};
pub use diagnosis::{Diagnosis, Resource, Shortfall};
pub use entities::{BlockEntities, Dropped, MachineKind};
pub use face_mode::{face_toward, FaceMode, FACE_STEPS};
pub use faces::MachineFace;
pub use factory::{Factory, ResidentKind};
pub use fuel_feed::FluidFuel;
pub use furnace::{Furnace, FurnaceBlock, FurnaceRecipe, FurnaceSpec};
pub use furnace_handle::FurnaceHandle;
pub use furnace_state::{FurnaceRunState, FurnaceState};
pub use gate::{Gate, SourceGate};
pub use haul::Haul;
pub use inventory::Inventory;
pub use machine::{Batch, Block, Machine};
pub use machine_blocks::{machine_block_glow, machine_block_names, register_machine_blocks};
pub use motors::{MotorsSave, MOTORS_DOMAIN};
pub use persist::{MachinesSave, MACHINES_DOMAIN};
pub use persist_line::{LineStatesSave, LINE_STATES_DOMAIN};
pub use persist_paged::BlockPages;
pub use persist_power::{PowerSave, POWER_DOMAIN};
pub use persist_remote::{RemoteLinksSave, REMOTE_LINKS_DOMAIN};
pub use plant::{
    DistrictStats, OrderSelector, ParallelStats, Plant, ProductionCursor, ProductionDelta,
    ProductionMirror, ProductionOverview, ProductionRow, RegionalFreight,
};
pub use power_blocks::{FuelSpec, GeneratorKind, PowerBlocks, SiteKind, SiteSpec, StorageKind};
pub use power_view::{GeneratorView, SourceStall, StorageView, Trend};
pub use probe::MachineProbe;
pub use recipe::{FluidId, FluidIo, ItemId, Mode, Recipe};
pub use solar::{is_daylight, next_daylight_edge_ms, sun_permille, FreeModel, DAYLIGHT_MS, DAY_MS};
pub use state::{ItemNames, MachineState, OrderState, SlotState};
pub use turn::{PowerClass, Turn};
pub use view::{BatchView, ItemIo, MachineView, Status};
pub use world_input::WorldInput;

/// 在基础沙盒之后追加工厂的设备、材料、输送部件和配方。全部内容装入后由宿主统一解析引用。
pub fn append_items(catalog: &mut mw_items::Catalog) -> Result<(), mw_items::DataError> {
    catalog.append(
        include_str!("../data/items.json"),
        include_str!("../data/recipes.json"),
    )
}
