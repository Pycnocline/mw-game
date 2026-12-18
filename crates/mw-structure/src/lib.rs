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
//!   change can touch, never by polling.
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

mod blueprint;
mod check;
mod data;
mod tracker;

pub use blueprint::{Blueprint, Cell, Facing, PortKind, Slot, Telescope};
pub use check::{check, Check, Formed, Issue, Report};
pub use data::BlueprintError;
pub use tracker::{StructureEvent, Structures};
