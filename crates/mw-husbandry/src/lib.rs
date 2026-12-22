//! Deterministic hive, pen and archive production without world handles.
//! Advance through the old input interval before reporting changed inputs.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod bee_data;
pub mod bio_creature_yield;
mod birth;
mod budget;
mod codec;
mod hive;
mod hive_save;
mod pen;
mod pen_save;
mod pod;
mod rules;
pub use bee_data::*;
pub use budget::*;
pub use hive::*;
pub use pen::*;
pub use pod::*;
pub use rules::*;
