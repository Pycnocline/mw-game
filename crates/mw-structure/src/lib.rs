//! Multiblock structures: recognise a built structure from a blueprint.
//!
//! This crate only answers "is it formed, what is missing, where are the ports".
//! What a formed structure *does* (workstations, heat, consumables) is a layer
//! above that reads [`StructureEvent`]s. It depends on `mw-world` and nothing else
//! of this project, so it can be developed and tested on its own.
//!
//! - [`Blueprint`]: cells relative to the controller, ports, an optional
//!   telescoping section; loaded from JSON by block name.
//! - [`check`]: a pure function over any [`mw_world::BlockAccess`].
//! - [`Structures`]: tracks controllers and rechecks only the structures a block
//!   change or a loaded chunk can touch, never by polling. A formed structure whose
//!   chunks go away is judged by what was last there; see [`Remembered`].
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod array_blueprint;
mod away;
mod blueprint;
pub mod bulk_furnace_blueprint;
pub mod catalyst_forge_blueprint;
mod check;
mod data;
mod event;
mod incremental;
mod index;
pub mod industry_structures_1;
pub mod industry_structures_2;
pub mod industry_structures_later;
mod layout;
mod memory;
mod plan;
pub mod power_plants;
pub mod resolver_blueprint;
mod scan;
pub mod smelter_blueprint;
pub mod star_forge_blueprint;
pub mod star_forge_rotors;
mod tracker;
pub mod vault_blueprint;

pub use away::Shape;
pub use blueprint::{Blueprint, Bounds, Cell, Facing, PortKind, Slot, Telescope};
pub use check::{check, Check, Formed, Issue, Report, MAX_ISSUES};
pub use data::BlueprintError;
pub use event::StructureEvent;
pub use memory::Remembered;
pub use plan::PlanCell;
pub use tracker::Structures;

/// 多方块结构状态变化事件值，可供订阅该事件的其他系统跨模块读取。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StructureChanged {
    /// 当前处于完整成形状态的多方块结构数量。
    pub formed: usize,
    /// 当前正在追踪的控制器数量。
    pub tracked: usize,
}
