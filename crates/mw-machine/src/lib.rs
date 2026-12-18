//! Processing machines as block entities: recipes, batches, progress and a plant
//! driver that schedules them against an `mw-power` grid.
//!
//! A machine knows nothing about world blocks. Callers give it a power port (a grid
//! node) and move items through the [`ItemIo`] trait, so the voxel world, logistics
//! and GUI layers can each hold it through the small trait they need.
//!
//! # Boundaries
//!
//! Depends on `mw-power` (grid), `mw-world` (blocks) and `mw-logistics` (only its
//! [`mw_logistics::store::ItemStore`] trait and link types); none of them depends
//! back. [`MachineFace`] is the single adapter between machines and item lines:
//! [`Factory::machine_face`] hands out a handle for a plant machine, and
//! [`Factory::add_item_link`] / [`Factory::add_fluid_link`] run lines on the same
//! clock as the grid and the machines.
#![forbid(unsafe_code)]

mod cables;
mod entities;
mod faces;
mod factory;
mod inventory;
mod machine;
mod plant;
mod power_blocks;
mod recipe;
mod view;

pub use cables::{CableKind, CableMap, Network, TIER_CAPACITY};
pub use entities::{BlockEntities, Dropped, MachineKind};
pub use faces::MachineFace;
pub use factory::Factory;
pub use inventory::Inventory;
pub use machine::{Batch, Block, Machine};
pub use plant::Plant;
pub use power_blocks::{FuelSpec, GeneratorKind, PowerBlocks, StorageKind};
pub use recipe::{ItemId, Mode, Recipe};
pub use view::{BatchView, ItemIo, MachineView, Status};
