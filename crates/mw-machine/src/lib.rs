//! Processing machines as block entities: recipes, batches, progress and a plant
//! driver that schedules them against an `mw-power` grid.
//!
//! A machine knows nothing about world blocks. Callers give it a power port (a grid
//! node) and move items through the [`ItemIo`] trait, so the voxel world, logistics
//! and GUI layers can each hold it through the small trait they need.
#![forbid(unsafe_code)]

mod cables;
mod entities;
mod factory;
mod inventory;
mod machine;
mod plant;
mod power_blocks;
mod recipe;
mod view;

pub use cables::{CableKind, CableMap, Network, TIER_CAPACITY};
pub use entities::{BlockEntities, Dropped, MachineKind};
pub use factory::Factory;
pub use inventory::Inventory;
pub use machine::{Batch, Block, Machine};
pub use plant::Plant;
pub use power_blocks::{FuelSpec, GeneratorKind, PowerBlocks, StorageKind};
pub use recipe::{ItemId, Mode, Recipe};
pub use view::{BatchView, ItemIo, MachineView, Status};
