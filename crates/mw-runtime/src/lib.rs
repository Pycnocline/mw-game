//! 世界运行时。模块独占自己的可变状态，透过有序事件和带版本的只读快照协作。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod command;
mod context;
mod module;
mod persist;
mod registry;
mod schedule;
mod store;
mod system;
mod world;

pub use command::{CommandError, RawCmd, Receipt};
pub use context::Context;
pub use module::{BuildError, Builder, Module, ModuleSet, WorldConfig};
pub use mw_save::{Reader, Writer};
pub use persist::{LoadReport, SaveError};
pub use registry::*;
pub use store::*;
pub use system::{Stage, System, Wake};
pub use world::{RunError, StepReport, World};
