//! Integer game-time rules for vats, lab queues, and trait previews.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
pub mod bio_culture_vat;
mod codec;
mod colony;
mod jobs;
mod lab;
mod preview;
mod ratio;
mod recipes;
mod stall;
mod vat;
mod vat_save;
pub use colony::*;
pub use jobs::*;
pub use lab::*;
pub use preview::*;
pub use ratio::*;
pub use recipes::*;
pub use stall::*;
pub use vat::*;
